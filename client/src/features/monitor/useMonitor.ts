import { computed, onScopeDispose, shallowRef, watch } from 'vue'
import { readMonitor, type Reading } from '../../gateways/monitor'
import { monitorSample } from './metrics'

type Visibility = Pick<Document, 'hidden' | 'addEventListener' | 'removeEventListener'>

export function useMonitor(session: () => string, visibility: Visibility = document) {
  const history = shallowRef<Reading[]>([])
  const busy = shallowRef(false)
  const status = shallowRef('')
  const sample = computed(() => monitorSample(history.value))
  const available = computed(() => history.value.length > 0)
  let timer: ReturnType<typeof setInterval> | undefined
  let generation = 0
  let disposed = false

  function stop() {
    generation++
    clearInterval(timer)
    timer = undefined
    history.value = []
  }
  async function refresh() {
    if (disposed || visibility.hidden || busy.value || !session()) return
    const ticket = generation
    const id = session()
    busy.value = true
    try {
      const result = await readMonitor(id)
      if (ticket !== generation || id !== session() || visibility.hidden) return
      const last = history.value.at(-1)
      const reset = last?.uptime != null && result.uptime != null && last.uptime > result.uptime
      // Sixteen rates need seventeen consecutive counter samples.
      history.value = reset ? [result] : [...history.value.slice(-16), result]
      status.value = '上次采样 ' + new Date().toLocaleTimeString('zh-CN', { hour12: false })
    } catch {
      if (ticket !== generation || id !== session() || visibility.hidden) return
      history.value = []
      status.value = '采样不可用，请检查连接或读取权限。'
    } finally {
      busy.value = false
      if (ticket !== generation && !disposed && !visibility.hidden) void refresh()
    }
  }
  function restart() {
    stop()
    status.value = visibility.hidden ? '采样已暂停' : '正在采样…'
    if (disposed || visibility.hidden || !session()) return
    timer = setInterval(refresh, 2000)
    void refresh()
  }
  visibility.addEventListener('visibilitychange', restart)
  watch(session, restart, { immediate: true })
  onScopeDispose(() => {
    disposed = true
    stop()
    visibility.removeEventListener('visibilitychange', restart)
  })
  return { sample, status, busy, available, refresh }
}
