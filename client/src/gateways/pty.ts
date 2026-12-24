import { Channel, invoke } from '@tauri-apps/api/core'

export type Address = { sessionId: string; terminalId: string }
const uuid = /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/
const chunk = 16_384
const maxPendingBytes = 4 * chunk
const maxPendingInputs = 256

export function isAddress(value: unknown): value is Address {
  return (
    !!value &&
    typeof value === 'object' &&
    Object.keys(value).length === 2 &&
    'sessionId' in value &&
    typeof value.sessionId === 'string' &&
    uuid.test(value.sessionId) &&
    'terminalId' in value &&
    typeof value.terminalId === 'string' &&
    uuid.test(value.terminalId)
  )
}

export async function openPty(sessionId: string) {
  const address = await invoke<unknown>('pty_open', { sessionId })
  if (!isAddress(address) || address.sessionId !== sessionId) throw new Error('终端标识无效')
  return address
}

export function closePty(address: Address) {
  return invoke<void>('pty_close', { address })
}

function parsePacket(event: unknown, seq: number) {
  if (
    !event ||
    typeof event !== 'object' ||
    Object.keys(event).length !== 2 ||
    !('seq' in event) ||
    event.seq !== seq ||
    !('bytes' in event) ||
    !Array.isArray(event.bytes) ||
    !event.bytes.length ||
    event.bytes.length > chunk
  )
    return
  const bytes = new Uint8Array(event.bytes.length)
  for (let i = 0; i < bytes.length; i++) {
    const value: unknown = event.bytes[i]
    if (typeof value !== 'number' || !Number.isInteger(value) || value < 0 || value > 255) return
    bytes[i] = value
  }
  return bytes
}

type Size = { cols: number; rows: number }

// Each closure belongs to one immutable PTY address, including across delayed IPC replies.
export function createPty(
  address: Address,
  write: (id: string, bytes: Uint8Array) => Promise<void>,
  exit: (code?: number) => void,
  notify: (message: string) => void,
  onLogin?: (time: number) => void,
) {
  let started = false
  let closed = false
  let rendering = false
  let next = 1
  const queue: Uint8Array[] = []
  let buffered = 0
  let requested: Size | undefined
  let sent: Size | undefined
  let resizing = false

  // Release an unmounted view before the native 30 s unclaimed-session deadline.
  const mounting = setTimeout(() => fail('终端加载超时，已停止该终端，请重新连接'), 15_000)

  function stop() {
    clearTimeout(mounting)
    closed = true
    queue.length = 0
    buffered = 0
    requested = undefined
  }
  function close() {
    if (closed) return
    stop()
    void closePty(address).catch(() => notify('无法确认远端终端已关闭'))
  }
  function fail(message: string) {
    if (closed) return
    close()
    exit()
    notify(message)
  }

  async function receive(event: unknown) {
    // The inventory transaction outlives a disconnect. Only this one-shot
    // result can settle after close, never a byte of terminal output.
    if (event && typeof event === 'object' && 'loginMs' in event) {
      const value = event.loginMs
      if (!onLogin || next !== 1 || Object.keys(event).length !== 1) return fail('终端登录状态无效')
      const record = onLogin
      onLogin = undefined
      if (value === null) notify('连接已建立，但最近登录时间未能保存')
      else if (
        typeof value === 'number' &&
        Number.isSafeInteger(value) &&
        value > 0 &&
        value <= 8.64e15
      )
        record(value)
      else fail('终端登录时间无效')
      return
    }
    if (closed) return
    const bytes = parsePacket(event, next)
    if (!bytes || rendering) return fail('终端输出顺序或内容无效，已停止该终端')
    rendering = true
    try {
      await write(address.terminalId, bytes)
      if (closed) return
      // Native code may send the next packet before this acknowledgment resolves.
      rendering = false
      const seq = next++
      await invoke('pty_ack', { address, seq })
    } catch {
      fail('终端输出或确认失败，已停止该终端')
    }
  }
  async function ready() {
    if (closed || started) return
    clearTimeout(mounting)
    started = true
    try {
      const events = new Channel<unknown>((event) => void receive(event))
      const code = await invoke<unknown>('pty_stream', { address, events })
      if (closed) return
      if (
        code !== null &&
        (typeof code !== 'number' || !Number.isInteger(code) || code < 0 || code > 0xffffffff)
      ) {
        fail('终端退出状态无效')
        return
      }
      stop()
      exit(code ?? undefined)
    } catch {
      fail('终端连接已中断')
    }
  }

  async function flushInput() {
    try {
      while (queue.length) {
        const bytes = queue[0]
        await invoke('pty_write', { address, bytes: Array.from(bytes) })
        if (closed) return
        buffered -= bytes.length
        queue.shift()
      }
    } catch {
      fail('终端输入发送失败，已停止该终端')
    }
  }
  function input(bytes: Uint8Array) {
    if (!started || closed || !bytes.length) return
    // Dropping individual keystrokes can change a later command. Never resume a partial input.
    if (
      bytes.length > chunk ||
      queue.length >= maxPendingInputs ||
      buffered + bytes.length > maxPendingBytes
    ) {
      fail('终端输入积压或过长，已停止该终端')
      return
    }
    queue.push(bytes.slice())
    buffered += bytes.length
    if (queue.length === 1) void flushInput()
  }

  async function resize(cols: number, rows: number) {
    if (
      !started ||
      closed ||
      !Number.isInteger(cols) ||
      !Number.isInteger(rows) ||
      cols < 2 ||
      cols > 512 ||
      rows < 1 ||
      rows > 256
    )
      return
    requested = { cols, rows }
    if (resizing) return
    resizing = true
    try {
      while (requested && (sent?.cols !== requested.cols || sent.rows !== requested.rows)) {
        sent = requested
        await invoke('pty_resize', { address, ...sent })
      }
    } catch {
      fail('终端尺寸同步失败，已停止该终端')
    } finally {
      resizing = false
    }
  }

  return { ready, input, resize, close }
}
