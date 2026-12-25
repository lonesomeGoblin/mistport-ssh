import { onScopeDispose, shallowRef } from 'vue'
import type { Host } from '../../domain/types'
import type { Gateway } from '../../gateways/desktop'

export type LoadState = 'loading' | 'ready' | 'failed'

// Never surface a raw native exception or a filesystem path to the user.
const saveErrors = new Set([
  '已存在同名连接',
  '请选择有效的单跳主机',
  '请填写有效的主机地址',
  '请填写有效的用户名',
  '暂不支持此认证方式',
  '请检查连接名称、分组和标签',
  '端口须为 1 到 65535 的整数',
])

export function useProfiles(
  gateway: Pick<Gateway, 'initialHosts' | 'save'> & { fixture?: boolean },
  notify: (message: string) => void,
) {
  const hosts = shallowRef<Host[]>([])
  const state = shallowRef<LoadState>('loading')
  const writes = new Set<string>()
  let active = true
  let refreshPending = false
  const waiters = new Set<() => void>()
  function finishRefresh() {
    for (const resume of waiters) resume()
    waiters.clear()
  }
  onScopeDispose(() => {
    active = false
    finishRefresh()
  })

  async function load() {
    state.value = 'loading'
    try {
      const result = gateway.initialHosts()
      const list = Array.isArray(result) ? result : await result
      if (!active) return
      hosts.value = list
      state.value = 'ready'
    } catch {
      if (active) state.value = 'failed'
    }
  }
  void load()

  function retry() {
    if (active && state.value === 'failed') return load()
  }

  function replace(host: Host) {
    const others = hosts.value.filter((item) => item.id !== host.id)
    hosts.value = [host, ...others].sort((a, b) => b.order - a.order)
  }

  async function save(input: Host) {
    if (!active) return
    if (writes.has(input.id)) {
      notify('该主机正在保存，请稍后再试')
      return
    }
    if (state.value !== 'ready') {
      notify(state.value === 'loading' ? '主机库正在加载，请稍后再试' : '主机库不可用，配置未保存')
      return
    }
    writes.add(input.id)
    let saved: Host | undefined
    try {
      const result = await gateway.save(input)
      if (!active) return
      saved = result
      replace(result)
      // A gateway edit can atomically invalidate several dependent timestamps.
      // Read the store's result so equivalent address spellings retain history.
      if (!gateway.fixture && hosts.value.some((host) => host.jump === result.id)) {
        refreshPending = true
        state.value = 'loading'
      }
    } catch (error) {
      if (!active) return
      if (error === '配置已变更，请重新加载后再试') {
        refreshPending = true
        state.value = 'loading'
        notify('配置已变更，草稿未保存。请核对最新配置后重新编辑')
      } else {
        notify(
          typeof error === 'string' && saveErrors.has(error) ? error : '主机库不可用，配置未保存',
        )
      }
    } finally {
      writes.delete(input.id)
      // Read a fresh snapshot only after every in-flight write has settled.
      if (active && refreshPending && !writes.size) {
        refreshPending = false
        await load()
        finishRefresh()
      } else if (active && refreshPending && saved) {
        // The last writer does the refresh. Only successful saves can lead
        // to an automatic connection and must wait for that snapshot.
        await new Promise<void>((resolve) => waiters.add(resolve))
      }
    }
    if (!active || !saved) return
    const current = hosts.value.find((host) => host.id === saved.id)
    if (current?.version !== saved.version) {
      notify('保存后配置再次变更，请重新核对连接')
      return
    }
    return saved
  }

  function markUsed(id: string) {
    const current = hosts.value.find((item) => item.id === id)
    if (current) replace({ ...current, order: Date.now(), used: '刚刚' })
  }

  // Session order, not the wall clock, decides which receipt is current.
  const latest = new Map<string, symbol>()
  function trackLogin({ id, version, jump }: Host, gatewaySnapshot?: Host) {
    const ticket = Symbol()
    latest.set(id, ticket)
    return (time: number) => {
      if (!active || latest.get(id) !== ticket) return
      latest.delete(id)
      const current = hosts.value.find((item) => item.id === id)
      if (
        jump &&
        (gatewaySnapshot?.id !== jump ||
          hosts.value.find((h) => h.id === jump)?.version !== gatewaySnapshot.version)
      )
        return
      if (current?.version === version) replace({ ...current, order: time, used: '' })
    }
  }

  return { hosts, state, retry, save, markUsed, trackLogin }
}
