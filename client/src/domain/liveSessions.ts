import { computed, onScopeDispose, shallowRef } from 'vue'
import { closePty, createPty, isAddress, openPty, type Address } from '../gateways/pty'
import type { Host, Terminal } from './types'

export { isAddress, type Address } from '../gateways/pty'

const identityFields: (keyof Host)[] = ['id', 'host', 'port', 'user', 'jump', 'auth', 'key', 'cert']
// Bind in-memory drafts and transfer controls to both ends of the verified route.
export function workspaceId(tab: Terminal) {
  return JSON.stringify(
    [tab.host, tab.jumpSnapshot].map((host) => host && identityFields.map((field) => host[field])),
  )
}
function sameIdentity(a: Host, b: Host) {
  return identityFields.every((field) => a[field] === b[field])
}

// A read-only tab may outlive edits to either saved endpoint. Never let its
// reconnect button silently select a different destination or gateway.
export function matchesRoute(tab: Terminal, host?: Host, jump?: Host) {
  if (!host || !sameIdentity(tab.host, host)) return false
  if (!host.jump) return !tab.jumpSnapshot && !jump
  return (
    !!jump &&
    !!tab.jumpSnapshot &&
    jump.id === host.jump &&
    !jump.jump &&
    sameIdentity(tab.jumpSnapshot, jump)
  )
}

export type Recovery = { kind: 'resume'; id: string } | { kind: 'review' } | { kind: 'reconnect' }
export function useLiveSessions(
  write: (id: string, bytes: Uint8Array) => Promise<void>,
  notify: (message: string) => void,
) {
  const tabs = shallowRef<Terminal[]>([])
  const activeId = shallowRef<string>()
  const active = computed(() => tabs.value.find((tab) => tab.id === activeId.value))
  const recovery = computed<Recovery | undefined>(() => {
    const previous = active.value
    if (!previous?.stopped) return
    const peer = tabs.value.find((tab) => !tab.stopped && tab.host.id === previous.host.id)
    if (!peer) return { kind: 'reconnect' }
    return matchesRoute(previous, peer.host, peer.jumpSnapshot)
      ? { kind: 'resume', id: peer.id }
      : { kind: 'review' }
  })
  const liveIds = computed(() => [
    ...new Set(tabs.value.filter((t) => !t.stopped).map((t) => t.host.id)),
  ])
  const jumpNames = computed(() => {
    const names = new Map<string, string>()
    for (const tab of tabs.value)
      if (!tab.stopped && tab.jumpSnapshot) names.set(tab.host.id, tab.jumpSnapshot.name)
    return names
  })
  // A refresh in another window may rename or retarget an online profile.
  // Keep its original revision for optimistic writes until disconnect.
  function visibleHost(saved: Host) {
    const current = tabs.value.find((tab) => !tab.stopped && tab.host.id === saved.id)?.host
    if (!current) return saved
    return current.name === saved.name && sameIdentity(current, saved) ? saved : current
  }
  const channels = new Map<string, ReturnType<typeof createPty>>()
  const ordinals = new Map<string, number>()
  const opening = new Set<string>()
  let disposed = false

  function stopped(id: string, exitCode?: number) {
    channels.delete(id)
    tabs.value = tabs.value.map((t) => (t.id === id ? { ...t, stopped: true, exitCode } : t))
  }

  function append(
    host: Host,
    address: Address,
    select: boolean,
    onLogin?: (time: number) => void,
    jump?: Host,
  ) {
    const { sessionId, terminalId: id } = address
    const ordinal = (ordinals.get(host.id) ?? 0) + 1
    ordinals.set(host.id, ordinal)
    const label = ordinal === 1 ? host.name : host.name + ' · ' + ordinal
    const tab = {
      id,
      sessionId,
      host: { ...host },
      jumpSnapshot: jump ? { ...jump } : undefined,
      label,
      ordinal,
    }
    channels.set(
      id,
      createPty({ ...address }, write, (code) => stopped(id, code), notify, onLogin),
    )
    tabs.value = [...tabs.value, tab]
    if (select) activeId.value = id
  }

  function discard(address: Address) {
    void closePty(address).catch(() => notify('无法确认新终端已关闭'))
  }
  function enter(host: Host, address: Address, onLogin?: (time: number) => void, jump?: Host) {
    if (
      !isAddress(address) ||
      tabs.value.some((t) => t.id === address.terminalId || t.sessionId === address.sessionId)
    )
      throw new Error('终端标识无效或重复')
    if (disposed || liveIds.value.includes(host.id)) {
      discard(address)
      throw new Error('主机会话不可用或已存在')
    }
    // Read-only history does not belong to the new SSH session.
    ordinals.delete(host.id)
    append(host, address, true, onLogin, jump)
  }

  function activate(id: string) {
    if (tabs.value.some((t) => t.id === id)) activeId.value = id
  }
  function resume(hostId: string, mode: 'live' | 'stopped' = 'live') {
    const tab = tabs.value.find((t) => t.host.id === hostId && !!t.stopped === (mode === 'stopped'))
    if (!tab) return false
    activeId.value = tab.id
    return true
  }

  async function add() {
    const source = active.value
    if (!source?.sessionId || source.stopped) {
      notify('请先选择在线终端')
      return
    }
    const sessionId = source.sessionId
    const origin = channels.get(source.id)
    if (!origin || opening.has(sessionId)) return
    opening.add(sessionId)
    try {
      const address = await openPty(sessionId)
      if (tabs.value.some((t) => t.id === address.terminalId)) throw new Error('终端标识重复')
      if (channels.get(source.id) !== origin) return discard(address)
      append(source.host, address, activeId.value === source.id, undefined, source.jumpSnapshot)
    } catch {
      if (channels.get(source.id) === origin) notify('无法新建终端')
    } finally {
      opening.delete(sessionId)
    }
  }

  function close(id: string) {
    const index = tabs.value.findIndex((t) => t.id === id)
    if (index < 0) return
    const target = tabs.value[index]
    if (!target.stopped && channels.size === 1) {
      notify('至少保留一个在线终端')
      return
    }
    channels.get(id)?.close()
    channels.delete(id)
    tabs.value = tabs.value.filter((t) => t.id !== id)
    if (!tabs.value.some((t) => t.host.id === target.host.id)) ordinals.delete(target.host.id)
    if (activeId.value === id) activeId.value = (tabs.value[index] ?? tabs.value[index - 1])?.id
  }

  function disconnect(hostId: string) {
    const selected = active.value?.host.id === hostId && !active.value.stopped
    for (const tab of tabs.value) {
      if (tab.host.id !== hostId || tab.stopped) continue
      channels.get(tab.id)?.close()
      stopped(tab.id)
    }
    // Only an explicit disconnect changes selection. A lost connection must
    // never redirect subsequent input to a different server.
    if (selected) {
      const remaining = tabs.value.findLast((tab) => !tab.stopped)
      if (remaining) activeId.value = remaining.id
    }
  }

  onScopeDispose(() => {
    disposed = true
    for (const channel of channels.values()) channel.close()
    channels.clear()
  }, true)

  return {
    tabs,
    active,
    liveIds,
    visibleHost,
    jumpNames,
    recovery,
    enter,
    resume,
    activate,
    add,
    close,
    disconnect,
    ready(id: string) {
      void channels.get(id)?.ready()
    },
    input(id: string, bytes: Uint8Array) {
      if (id === activeId.value) channels.get(id)?.input(bytes)
    },
    resize(id: string, cols: number, rows: number) {
      void channels.get(id)?.resize(cols, rows)
    },
  }
}
