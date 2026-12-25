import { effectScope } from 'vue'
import { beforeEach, expect, it, vi } from 'vitest'
import { useLiveSessions, isAddress, matchesRoute } from '../src/domain/liveSessions'
import { emptyHost } from '../src/features/directory/hosts'

const ipc = vi.hoisted(() =>
  vi.fn<(name: string, args: Record<string, unknown>) => Promise<unknown>>(),
)
vi.mock('@tauri-apps/api/core', () => ({
  invoke: ipc,
  Channel: class {
    constructor(readonly onmessage: (event: unknown) => void) {}
  },
}))

const host = { ...emptyHost(), id: 'a'.repeat(32), name: 'one' }
const other = { ...host, id: 'b'.repeat(32), name: 'two' }
const a = { sessionId: crypto.randomUUID(), terminalId: crypto.randomUUID() }
const b = { sessionId: crypto.randomUUID(), terminalId: crypto.randomUUID() }
const a2 = { sessionId: a.sessionId, terminalId: crypto.randomUUID() }
const packet = { seq: 1, bytes: [0, 128, 255] }
const write = vi.fn<(id: string, bytes: Uint8Array) => Promise<void>>()
const notify = vi.fn<(message: string) => void>()
function create() {
  return useLiveSessions(write, notify)
}
function deferred<T = void>() {
  let resolve!: (value: T) => void
  let reject!: (error: unknown) => void
  const promise = new Promise<T>((ok, fail) => {
    resolve = ok
    reject = fail
  })
  return { promise, resolve, reject }
}
function calls(name: string) {
  return ipc.mock.calls.filter(([cmd]) => cmd === name).map(([, args]) => args)
}
function stream(index = 0) {
  const events = calls('pty_stream')[index]?.events
  if (
    !events ||
    typeof events !== 'object' ||
    !('onmessage' in events) ||
    typeof events.onmessage !== 'function'
  )
    throw new Error('缺少输出通道')
  const send = events.onmessage
  return (event: unknown) => send(event)
}
it('在线期间保留已连接的目标，更新收藏但不把其他窗口的新地址展示为在线', () => {
  const r = create()
  const renamed = { ...host, name: 'new', host: 'other.example.invalid', version: 3 }
  const favorite = { ...host, favorite: true, version: 2 }
  r.enter(host, a)
  expect(r.visibleHost(favorite)).toBe(favorite)
  expect(r.visibleHost(renamed)).toEqual(host)
  expect(r.visibleHost(other)).toBe(other)
  r.disconnect(host.id)
  expect(r.visibleHost(renamed)).toBe(renamed)
})

it('同一会话的所有终端保留实际跳板快照，断开后释放在线路径', async () => {
  const r = create()
  const gate = { ...other }
  const target = { ...host, jump: gate.id }
  r.enter(target, a, undefined, gate)
  gate.name = '已修改'
  expect(r.jumpNames.value.get(target.id)).toBe(other.name)
  await r.add()
  r.close(a.terminalId)
  expect(r.jumpNames.value.get(target.id)).toBe(other.name)
  r.disconnect(target.id)
  expect(r.jumpNames.value.has(target.id)).toBe(false)
})
it('只允许原目标和原跳板重新核验，修改收藏或名称不改变连接身份', () => {
  const r = create()
  const target = { ...host, jump: other.id }
  r.enter(target, a, undefined, other)
  r.disconnect(host.id)
  const stopped = r.active.value
  if (!stopped) throw new Error('未保留历史')
  expect(
    matchesRoute(stopped, { ...target, favorite: true }, { ...other, name: 'renamed', version: 5 }),
  ).toBe(true)
  expect(matchesRoute(stopped, target)).toBe(false)
  expect(matchesRoute(stopped, { ...target, jump: '' })).toBe(false)
  for (const change of [
    { host: 'changed.invalid' },
    { user: 'changed' },
    { port: '2201' },
    { auth: 'agent' },
  ] as const) {
    expect(matchesRoute(stopped, { ...target, ...change }, other)).toBe(false)
    expect(matchesRoute(stopped, target, { ...other, ...change })).toBe(false)
  }
  expect(matchesRoute(stopped, target, { ...other, id: host.id })).toBe(false)
  expect(matchesRoute(stopped, undefined, other)).toBe(false)
})

it('网络中断不会自动建立新会话，手动重连后不重发队列或接收旧输出', async () => {
  const lost = deferred<number | null>()
  ipc.mockReturnValueOnce(lost.promise)
  const r = opened()
  const old = stream()
  const pending = deferred()
  ipc.mockReturnValueOnce(pending.promise)
  r.input(a.terminalId, new Uint8Array([1]))
  r.input(a.terminalId, new Uint8Array([2]))
  lost.resolve(null)
  await lost.promise
  expect(r.liveIds.value).toEqual([])
  expect(calls('pty_open')).toHaveLength(0)
  expect(calls('pty_stream')).toHaveLength(1)
  r.enter(host, b)
  r.ready(b.terminalId)
  pending.resolve()
  await pending.promise
  old(packet)
  stream(1)(packet)
  await Promise.resolve()
  expect(r.tabs.value[0].stopped).toBe(true)
  expect(calls('pty_write')).toEqual([{ address: a, bytes: [1] }])
  expect(write).toHaveBeenCalledExactlyOnceWith(b.terminalId, new Uint8Array(packet.bytes))
  expect(r.active.value?.ordinal).toBe(1)
})

it('同一配置改绑后已有在线会话时，旧标签只能引导核对，不能切到另一端', () => {
  for (const change of ['target', 'jump', 'name']) {
    const r = create()
    const target = { ...host, jump: other.id }
    r.enter(target, a, undefined, other)
    r.disconnect(target.id)
    r.enter(
      change === 'target' ? { ...target, user: 'someone' } : target,
      b,
      undefined,
      change === 'jump'
        ? { ...other, host: 'another.example.invalid' }
        : { ...other, name: 'renamed' },
    )
    r.activate(a.terminalId)
    expect(r.recovery.value).toEqual(
      change === 'name' ? { kind: 'resume', id: b.terminalId } : { kind: 'review' },
    )
    expect(r.active.value?.id).toBe(a.terminalId)
    r.disconnect(target.id)
    expect(r.recovery.value).toEqual({ kind: 'reconnect' })
  }
})

function opened() {
  const sessions = create()
  sessions.enter(host, a)
  sessions.ready(a.terminalId)
  return sessions
}
beforeEach(() => {
  vi.resetAllMocks()
  write.mockResolvedValue(undefined)
  ipc.mockImplementation(async (name) => {
    if (name === 'pty_stream') return new Promise(() => {})
    if (name === 'pty_open') return a2
  })
})

it('只接受后端返回的完整 UUID v4 地址，不接管重复标识或其它会话的通道', async () => {
  const r = create()
  for (const bad of [
    null,
    {},
    { ...a, extra: true },
    { ...a, sessionId: 'oops' },
    { ...a, terminalId: '00000000-4000-3000-8000-000000000001' },
  ]) {
    expect(isAddress(bad)).toBe(false)
  }
  expect(() => r.enter(host, { ...a, sessionId: 'bad' })).toThrow()
  expect(r.tabs.value).toEqual([])
  r.enter(host, a)
  expect(() => r.enter(other, a)).toThrow()
  ipc.mockResolvedValueOnce(b)
  await r.add()
  expect(calls('pty_close')).toEqual([])
  expect(r.tabs.value.map((t) => t.id)).toEqual([a.terminalId])
  expect(notify).toHaveBeenCalledOnce()
})

it('标签共享同一主机连接，输出绑定原地址，切换不会抢占迟到的新标签', async () => {
  const r = opened()
  r.ready(a.terminalId)
  const next = deferred<typeof a2>()
  ipc.mockReturnValueOnce(next.promise)
  const first = r.add()
  await r.add()
  r.enter(other, b)
  r.ready(b.terminalId)
  next.resolve(a2)
  await first
  expect(calls('pty_open')).toEqual([{ sessionId: a.sessionId }])
  expect(r.active.value?.id).toBe(b.terminalId)
  expect(r.liveIds.value).toEqual([host.id, other.id])
  expect(r.tabs.value.map((t) => t.label)).toEqual(['one', 'two', 'one · 2'])
  stream(0)(packet)
  stream(1)({ seq: 1, bytes: [3] })
  await Promise.resolve()
  expect(write.mock.calls).toEqual([
    [a.terminalId, new Uint8Array(packet.bytes)],
    [b.terminalId, new Uint8Array([3])],
  ])
  expect(calls('pty_ack')).toEqual([
    { address: a, seq: 1 },
    { address: b, seq: 1 },
  ])
  r.close(b.terminalId)
  expect(r.active.value?.id).toBe(a2.terminalId)
  expect(r.resume(host.id)).toBe(true)
  expect(r.active.value?.id).toBe(a.terminalId)
  expect(calls('pty_close')).toEqual([{ address: b }])
})

it('只在写完后确认一次；ACK 的 IPC 返回可以晚于下一包', async () => {
  opened()
  const output = deferred(),
    receipt = deferred()
  write.mockReturnValueOnce(output.promise)
  ipc.mockReturnValueOnce(receipt.promise)
  const send = stream()
  send(packet)
  expect(calls('pty_ack')).toHaveLength(0)
  output.resolve()
  await output.promise
  expect(calls('pty_ack')).toEqual([{ address: a, seq: 1 }])
  send({ seq: 2, bytes: Array(16384).fill(1) })
  await Promise.resolve()
  receipt.resolve()
  expect(calls('pty_ack')).toEqual([
    { address: a, seq: 1 },
    { address: a, seq: 2 },
  ])
  expect(notify).not.toHaveBeenCalled()
})

it.each([
  null,
  { seq: 2, bytes: [1] },
  { ...packet, bytes: [] },
  { ...packet, bytes: [256] },
  { ...packet, bytes: [-1] },
  { ...packet, bytes: [1.2] },
  { ...packet, bytes: Array(16385).fill(2) },
])('拒绝乱序、越界或空数据，故障只终止当前终端 %#', (bad) => {
  const r = opened()
  r.enter(other, b)
  stream()(bad)
  stream()(packet)
  expect(write).not.toHaveBeenCalled()
  expect(calls('pty_ack')).toEqual([])
  expect(calls('pty_close')).toEqual([{ address: a }])
  expect(r.liveIds.value).toEqual([other.id])
})

it('不缓存未获确认的并发数据，也不确认迟到的写入', async () => {
  const r = opened()
  const waiting = deferred()
  write.mockReturnValueOnce(waiting.promise)
  stream()(packet)
  stream()(packet)
  waiting.resolve()
  await waiting.promise
  expect(write).toHaveBeenCalledOnce()
  expect(r.active.value?.stopped).toBe(true)
  expect(calls('pty_ack')).toHaveLength(0)
})

it('主动断开当前主机选中剩余最后一个在线终端，保留只读历史且不抢占其他主机', async () => {
  const r = create()
  r.enter(host, a)
  r.enter(other, b)
  r.activate(a.terminalId)
  ipc.mockResolvedValueOnce(a2)
  await r.add()
  r.activate(b.terminalId)
  r.disconnect(other.id)
  expect(r.active.value?.id).toBe(a2.terminalId)
  expect(r.liveIds.value).toEqual([host.id])
  expect(r.tabs.value.find((tab) => tab.id === b.terminalId)?.stopped).toBe(true)
  const fresh = { sessionId: crypto.randomUUID(), terminalId: crypto.randomUUID() }
  r.enter(other, fresh)
  r.activate(a.terminalId)
  r.disconnect(other.id)
  expect(r.active.value?.id).toBe(a.terminalId)
  r.disconnect(host.id)
  expect(r.active.value?.stopped).toBe(true)
  expect(r.liveIds.value).toEqual([])
  expect(calls('pty_close')).toEqual([b, fresh, a, a2].map((address) => ({ address })))
})

it('意外断线留在原只读标签，不将后续输入转给仍在线的主机', async () => {
  const r = opened()
  const lost = deferred<number | null>()
  ipc.mockReturnValueOnce(lost.promise)
  r.enter(other, b)
  r.ready(b.terminalId)
  lost.resolve(null)
  await lost.promise
  expect(r.liveIds.value).toEqual([host.id])
  expect(r.active.value?.id).toBe(b.terminalId)
  expect(r.active.value?.stopped).toBe(true)
  r.input(b.terminalId, new Uint8Array([65]))
  await Promise.resolve()
  expect(calls('pty_write')).toHaveLength(0)
})

it('主动断开保留只读输出，释放迟到的新通道且不影响后续登录', async () => {
  const result = deferred<number>()
  ipc.mockReturnValueOnce(result.promise)
  const r = opened()
  const send = stream()
  const next = deferred<typeof a2>()
  ipc.mockReturnValueOnce(next.promise)
  const adding = r.add()
  r.disconnect(host.id)
  r.disconnect(host.id)
  expect(r.resume(host.id)).toBe(false)
  expect(r.resume(host.id, 'stopped')).toBe(true)
  r.enter(host, b)
  next.resolve(a2)
  await adding
  send(packet)
  result.reject(new Error('private'))
  await Promise.resolve()
  expect(write).not.toHaveBeenCalled()
  expect(r.active.value?.id).toBe(b.terminalId)
  expect(r.liveIds.value).toEqual([host.id])
  expect(calls('pty_close')).toEqual([{ address: a }, { address: a2 }])
  expect(notify).not.toHaveBeenCalled()
  r.close(b.terminalId)
  expect(r.tabs.value).toHaveLength(2)
  r.close(a.terminalId)
  expect(r.tabs.value.map((t) => t.id)).toEqual([b.terminalId])
})

it.each([0, 23, null])('自然退出后不再发送，最后一个只读标签可关闭，退出值 %s', async (code) => {
  ipc.mockResolvedValueOnce(code)
  const r = opened()
  await Promise.resolve()
  expect(r.active.value?.stopped).toBe(true)
  expect(r.active.value?.exitCode).toBe(code ?? undefined)
  expect(r.liveIds.value).toEqual([])
  r.input(a.terminalId, new Uint8Array([1]))
  r.resize(a.terminalId, 80, 20)
  r.ready(a.terminalId)
  r.close(a.terminalId)
  expect(r.active.value).toBeUndefined()
  expect(ipc).toHaveBeenCalledTimes(1)
})

it('每个终端的输入独立串行，复制待发字节并在首次失败后丢弃排队内容', async () => {
  const r = opened()
  const first = deferred()
  ipc.mockReturnValueOnce(first.promise).mockRejectedValueOnce('secret output')
  const bytes = new Uint8Array([0, 255])
  for (let i = 0; i < 3; i++) r.input(a.terminalId, bytes)
  bytes.fill(99)
  expect(calls('pty_write')).toEqual([{ address: a, bytes: [0, 255] }])
  first.resolve()
  await first.promise
  await Promise.resolve()
  expect(calls('pty_write')).toEqual([
    { address: a, bytes: [0, 255] },
    { address: a, bytes: [0, 255] },
  ])
  expect(r.liveIds.value).toEqual([])
  expect(notify).toHaveBeenCalledOnce()
  expect(notify.mock.calls[0][0]).not.toContain('secret')
})

it.each([
  [16384, 5],
  [1, 257],
  [16385, 1],
])('阻止积压和超长输入，不重发部分命令 %i x %i', async (size, count) => {
  const r = opened()
  const first = deferred()
  ipc.mockImplementation((name) => (name === 'pty_write' ? first.promise : Promise.resolve()))
  for (let i = 0; i < count; i++) r.input(a.terminalId, new Uint8Array(size))
  first.resolve()
  await first.promise
  expect(calls('pty_write')).toHaveLength(size > 16384 ? 0 : 1)
  expect(r.active.value?.stopped).toBe(true)
  expect(calls('pty_close')).toEqual([{ address: a }])
})

it('尺寸同步合并中间帧，去重并拒绝无效范围', async () => {
  const r = opened()
  const first = deferred()
  ipc.mockReturnValueOnce(first.promise)
  for (const [cols, rows] of [
    [1, 1],
    [2, 0],
    [513, 1],
    [80.5, 24],
    [80, 257],
    [2, 1],
    [2, 1],
    [100, 50],
    [512, 256],
  ])
    r.resize(a.terminalId, cols, rows)
  expect(calls('pty_resize')).toHaveLength(1)
  first.resolve()
  await first.promise
  await Promise.resolve()
  r.resize(a.terminalId, 512, 256)
  expect(calls('pty_resize')).toEqual([
    { address: a, cols: 2, rows: 1 },
    { address: a, cols: 512, rows: 256 },
  ])
})

it('销毁组件时关闭全部通道，不确认未完成的渲染', async () => {
  const scope = effectScope()
  const done = deferred()
  write.mockReturnValueOnce(done.promise)
  scope.run(() => {
    const r = opened()
    r.enter(other, b)
    stream()(packet)
  })
  scope.stop()
  done.resolve()
  await done.promise
  expect(calls('pty_close')).toEqual([{ address: a }, { address: b }])
  expect(calls('pty_ack')).toEqual([])
})

it('挂载前或来自后台终端的输入不下发，关闭时丢弃待发队列', async () => {
  const r = create()
  r.enter(host, a)
  const bytes = new Uint8Array([120])
  r.input(a.terminalId, bytes)
  r.ready(a.terminalId)
  r.enter(other, b)
  r.ready(b.terminalId)
  r.input(a.terminalId, bytes)
  r.activate(a.terminalId)
  const sending = deferred()
  ipc.mockReturnValueOnce(sending.promise)
  r.input(a.terminalId, bytes)
  r.input(a.terminalId, bytes)
  r.close(a.terminalId)
  sending.resolve()
  await sending.promise
  expect(calls('pty_write')).toEqual([{ address: a, bytes: [120] }])
  expect(r.liveIds.value).toEqual([other.id])
  expect(r.active.value?.id).toBe(b.terminalId)
})

it.each(['render', 'ack', 'resize'])(
  '处理 %s 失败时只关闭原始通道一次，不透传错误详情',
  async (failure) => {
    const r = opened()
    const error = new Error('private')
    if (failure === 'render') write.mockRejectedValueOnce(error)
    else ipc.mockRejectedValueOnce(error)
    if (failure === 'resize') r.resize(a.terminalId, 120, 32)
    else stream()(packet)
    await Promise.resolve()
    await Promise.resolve()
    expect(calls('pty_close')).toEqual([{ address: a }])
    expect(calls('pty_ack')).toHaveLength(failure === 'ack' ? 1 : 0)
    expect(r.liveIds.value).toEqual([])
    expect(notify).toHaveBeenCalledOnce()
    expect(notify.mock.calls[0][0]).not.toContain('private')
  },
)

it('拒绝重复登录且不干扰原通道，单独关闭重复登录的有效地址', () => {
  const r = opened()
  expect(() => r.enter(host, b)).toThrow()
  expect(calls('pty_close')).toEqual([{ address: b }])
  expect(r.active.value?.id).toBe(a.terminalId)
  expect(r.liveIds.value).toEqual([host.id])
})

it('拒绝异常退出状态并禁止从已退出标签新建通道', async () => {
  ipc.mockResolvedValueOnce(-1)
  const r = opened()
  await Promise.resolve()
  await r.add()
  expect(r.active.value?.stopped).toBe(true)
  expect(r.active.value?.exitCode).toBeUndefined()
  expect(calls('pty_open')).toEqual([])
  expect(calls('pty_close')).toEqual([{ address: a }])
})

it('附加终端的迟到退出不影响仍在线的同主机通道', async () => {
  const r = opened()
  await r.add()
  const ending = deferred<number>()
  ipc.mockReturnValueOnce(ending.promise)
  r.ready(a2.terminalId)
  r.close(a2.terminalId)
  ending.resolve(0)
  await ending.promise
  expect(r.liveIds.value).toEqual([host.id])
  expect(r.tabs.value.map((t) => t.id)).toEqual([a.terminalId])
  expect(calls('pty_close')).toEqual([{ address: a2 }])
})

it('挂载超时仅回收未就绪终端，忽略迟到的 ready 并允许重新连接', async () => {
  vi.useFakeTimers()
  try {
    const r = opened()
    await r.add()
    r.close(a2.terminalId)
    r.enter(other, b)
    await vi.advanceTimersByTimeAsync(16_000)
    r.ready(b.terminalId)
    expect(calls('pty_stream')).toHaveLength(1)
    expect(calls('pty_close')).toEqual([{ address: a2 }, { address: b }])
    expect(r.liveIds.value).toEqual([host.id])
    expect(r.active.value?.stopped).toBe(true)
    expect(notify).toHaveBeenCalledOnce()
    expect(notify).toHaveBeenCalledWith(expect.stringContaining('终端加载超时'))
    r.enter(other, { sessionId: crypto.randomUUID(), terminalId: crypto.randomUUID() })
    r.disconnect(other.id)
    expect(vi.getTimerCount()).toBe(0)
  } finally {
    vi.useRealTimers()
  }
})

it('仅首个已接管通道接收后台成功时间，加开和断开后均不可改写', async () => {
  const record = vi.fn()
  const r = create()
  r.enter(host, a, record)
  expect(record).not.toHaveBeenCalled()
  r.ready(a.terminalId)
  const event = { loginMs: 1777777777000 }
  const send = stream()
  send(event)
  expect(record).toHaveBeenCalledWith(event.loginMs)
  send(packet)
  await Promise.resolve()
  expect(calls('pty_ack')).toEqual([{ address: a, seq: 1 }])
  await r.add()
  r.ready(a2.terminalId)
  stream(1)(event)
  expect(calls('pty_close')).toEqual([{ address: a2 }])
  r.disconnect(host.id)
  send(event)
  expect(record).toHaveBeenCalledOnce()
})

it('历史未能落库时告警，保留已认证会话，拒绝重复事件', () => {
  const record = vi.fn()
  const r = create()
  r.enter(host, a, record)
  r.ready(a.terminalId)
  const send = stream()
  send({ loginMs: null })
  expect(notify).toHaveBeenCalledWith('连接已建立，但最近登录时间未能保存')
  expect(r.liveIds.value).toEqual([host.id])
  send({ loginMs: 1 })
  expect(r.liveIds.value).toEqual([])
  expect(record).not.toHaveBeenCalled()
})

it.each([0, -1, 1.5, '1', 8.64e15 + 1])('拒绝无效登录时间 %s', (loginMs) => {
  const r = create()
  const record = vi.fn()
  r.enter(host, a, record)
  r.ready(a.terminalId)
  stream()({ loginMs })
  expect(record).not.toHaveBeenCalled()
  expect(r.liveIds.value).toEqual([])
})

it('立即断开后仍接收首条已提交的时间，但旧终端输出仍被隔离', () => {
  const record = vi.fn()
  const r = create()
  r.enter(host, a, record)
  r.ready(a.terminalId)
  const send = stream()
  r.disconnect(host.id)
  send({ loginMs: 42 })
  send(packet)
  send({ loginMs: 43 })
  expect(record).toHaveBeenCalledExactlyOnceWith(42)
  expect(write).not.toHaveBeenCalled()
  expect(r.liveIds.value).toEqual([])
})
