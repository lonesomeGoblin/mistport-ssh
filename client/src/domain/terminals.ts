import { computed, shallowRef } from 'vue'
import type { Terminal, Host } from './types'
import type { Gateway } from '../gateways/desktop'

export function useTerminalRegistry(gateway: Gateway) {
  const tabs = shallowRef<Terminal[]>([])
  const activeId = shallowRef<string>()
  const active = computed(() => tabs.value.find((t) => t.id === activeId.value))
  const liveIds = computed(() => [...new Set(tabs.value.map((t) => t.host.id))])
  const ordinals = new Map<string, number>()
  const pending = new Map<string, AbortController>()
  let intent = 0
  let serial = 0

  function append(host: Host) {
    const ordinal = (ordinals.get(host.id) ?? 0) + 1
    ordinals.set(host.id, ordinal)
    const label = ordinal === 1 ? host.name : host.name + ' · ' + ordinal
    const terminal = { id: 'terminal-' + ++serial, host: { ...host }, label, ordinal }
    tabs.value = [...tabs.value, terminal]
    activeId.value = terminal.id
  }
  function cancel() {
    intent++
    for (const task of pending.values()) task.abort()
    pending.clear()
  }
  async function enter(host: Host) {
    if (pending.has(host.id)) return false
    cancel()
    const existing = tabs.value.find((t) => t.host.id === host.id)
    if (existing) {
      activeId.value = existing.id
      return true
    }
    const sequence = intent
    const task = new AbortController()
    pending.set(host.id, task)
    try {
      await gateway.open(host, task.signal)
      if (task.signal.aborted || sequence !== intent) return false
      append(host)
      return true
    } catch (error) {
      if (task.signal.aborted) return false
      throw error
    } finally {
      if (pending.get(host.id) === task) pending.delete(host.id)
    }
  }
  function add() {
    if (active.value) append(active.value.host)
  }
  function activate(id: string) {
    if (tabs.value.some((t) => t.id === id)) activeId.value = id
  }
  function close(id: string) {
    const index = tabs.value.findIndex((t) => t.id === id)
    if (index < 0) return
    if (tabs.value.length === 1) return '至少保留一个终端'
    const hostId = tabs.value[index].host.id
    tabs.value = tabs.value.filter((t) => t.id !== id)
    if (activeId.value === id) activeId.value = (tabs.value[index] ?? tabs.value[index - 1]).id
    if (!liveIds.value.includes(hostId)) ordinals.delete(hostId)
  }
  function disconnect(hostId: string) {
    const wasActive = active.value?.host.id === hostId
    pending.get(hostId)?.abort()
    pending.delete(hostId)
    tabs.value = tabs.value.filter((t) => t.host.id !== hostId)
    ordinals.delete(hostId)
    if (wasActive) activeId.value = tabs.value.at(-1)?.id
  }
  return { tabs, active, liveIds, enter, add, activate, close, disconnect, cancel }
}
