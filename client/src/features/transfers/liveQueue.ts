import { computed, shallowReactive } from 'vue'
import { control, start, type Direction, type Progress } from '../../gateways/transfer'
import { workspaceId } from '../../domain/liveSessions'
import type { Terminal } from '../../domain/types'
import type { Transfer } from './queue'

export type TransferRequest = { tab: Terminal; direction: Direction; path: string }
export type LiveTransfer = Omit<Transfer, 'status'> & {
  status: Transfer['status'] | 'failed' | 'cancelled'
  direction: Direction
  message: string
  unknownSize: boolean
}
interface Job {
  id: number
  host: string
  sessionId: string
  route: string
  direction: Direction
  progress: Progress
}
function finished({ progress: { status } }: Job) {
  return status === 'completed' || status === 'cancelled' || status === 'failed'
}
function size(n: number) {
  if (n < 1024) return n + ' B'
  if (n < 1048576) return (n / 1024).toFixed(1) + ' KiB'
  return (n / 1048576).toFixed(2) + ' MiB'
}
export function useLiveQueue(
  tabs: () => Terminal[],
  notify: (message: string) => void,
  show: () => void,
  uploaded: (sessionId: string, path: string) => void,
) {
  const jobs = shallowReactive(new Map<number, Job>())
  let next = 0
  const pending = computed(() => [...jobs.values()].filter((job) => !finished(job)).length)
  const tasks = computed<LiveTransfer[]>(() =>
    [...jobs.values()].map((job) => {
      const { path, bytes, total, status, message } = job.progress
      return {
        id: job.id,
        hostId: job.sessionId,
        host: job.host,
        path,
        name: path.slice(path.lastIndexOf('/') + 1),
        folder: false,
        direction: job.direction,
        status: status === 'completed' ? 'done' : status === 'running' ? 'downloading' : status,
        message:
          job.progress.partialName && (status === 'cancelled' || status === 'failed')
            ? message + ' · ' + job.progress.partialName
            : message,
        size: size(bytes) + (total === null ? '' : ' / ' + size(total)),
        unknownSize: total === null,
        progress: status === 'completed' ? 100 : total ? Math.min(99, (bytes / total) * 100) : 0,
      }
    }),
  )
  function session(route: string) {
    return tabs().find((t) => !t.stopped && t.sessionId && workspaceId(t) === route)?.sessionId
  }
  async function enqueue({ tab, direction, path }: TransferRequest) {
    if (tab.stopped || !tab.sessionId) return
    const sessionId = tab.sessionId
    const route = workspaceId(tab)
    const id = ++next
    let complete = false
    try {
      const started = await start(sessionId, direction, path, (progress) => {
        if (complete) return
        const job = { id, route, sessionId, host: tab.host.name, direction, progress }
        jobs.set(id, job)
        complete = finished(job)
        if (progress.status === 'completed' && direction === 'upload') {
          const live = session(route)
          if (live) uploaded(live, progress.path)
        }
        if (progress.status === 'failed' || progress.status === 'paused') notify(progress.message)
      })
      if (started) show()
    } catch (e) {
      notify(e instanceof Error ? e.message : '无法加入传输队列')
    }
  }
  async function operate(id: number, remove = false) {
    const job = jobs.get(id)
    if (!job) return
    if (finished(job)) {
      if (remove) jobs.delete(id)
      return
    }
    const live = session(job.route)
    if (!live && !(remove && job.direction === 'download')) return notify('请先重新连接原主机。')
    try {
      await control(
        live ?? job.sessionId,
        job.progress.jobId,
        remove ? 'cancel' : job.progress.status === 'paused' ? 'resume' : 'pause',
      )
    } catch (e) {
      notify(e instanceof Error ? e.message : '无法操作传输任务')
    }
  }
  async function abandon(id: number) {
    const job = jobs.get(id)
    if (!job || job.direction !== 'upload' || job.progress.status !== 'paused') return
    try {
      await control(job.sessionId, job.progress.jobId, 'abandon')
    } catch (e) {
      notify(e instanceof Error ? e.message : '无法放弃任务')
    }
  }
  function clear() {
    for (const [id, job] of jobs) if (finished(job)) jobs.delete(id)
  }
  return {
    pending,
    tasks,
    enqueue,
    abandon,
    toggle: (id: number) => operate(id),
    remove: (id: number) => operate(id, true),
    clear,
  }
}
