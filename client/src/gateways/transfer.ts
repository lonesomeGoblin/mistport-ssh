import { Channel, invoke, isTauri } from '@tauri-apps/api/core'
import { validPath } from './sftp'

export type Direction = 'upload' | 'download'
export type Action = 'resume' | 'pause' | 'cancel' | 'abandon'
export interface Progress {
  jobId: string
  status: 'queued' | 'running' | 'paused' | 'completed' | 'cancelled' | 'failed'
  path: string
  bytes: number
  total: number | null
  message: string
  partialName?: string
}
function count(value: unknown): value is number {
  return typeof value === 'number' && Number.isSafeInteger(value) && value >= 0
}
function valid(value: unknown, id: string): value is Progress {
  if (!value || typeof value !== 'object') return false
  const v: Partial<Record<keyof Progress, unknown>> = value
  return (
    v.jobId === id &&
    (v.partialName === undefined ||
      (typeof v.partialName === 'string' &&
        /^\.mistport-[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}\.part$/.test(
          v.partialName,
        ))) &&
    validPath(v.path) &&
    v.path !== '/' &&
    count(v.bytes) &&
    (v.total === null || (count(v.total) && v.total >= v.bytes)) &&
    (v.status === 'queued' ||
      v.status === 'running' ||
      v.status === 'paused' ||
      v.status === 'cancelled' ||
      v.status === 'failed' ||
      (v.status === 'completed' && v.total === v.bytes)) &&
    typeof v.message === 'string' &&
    /^[\p{Script=Han}，。 、]{1,80}$/u.test(v.message)
  )
}
const errors = new Map([
  ['directory', '请在选定的下载目录中保存，或在设置中重新选择目录。'],
  ['duplicate', '该文件或目标路径已有传输任务。'],
  ['unavailable', '请先重新连接原主机。'],
  ['changed', '原连接身份已变更，不能继续传输。'],
  ['busy', '任务正在处理或队列已满，请稍后重试。'],
  ['local', '本机文件不可用，请检查权限、剩余空间和同名文件。'],
])
function failure(e: unknown, requestId: string) {
  return e &&
    typeof e === 'object' &&
    'requestId' in e &&
    e.requestId === requestId &&
    'code' in e &&
    typeof e.code === 'string'
    ? e.code
    : ''
}
export async function downloadDirectory(action: 'choose' | 'reset') {
  if (!isTauri()) throw new Error('请在桌面应用中选择本机目录。')
  try {
    const name = await invoke<unknown>('download_directory', { action })
    if (action === 'reset' && name === null) return ''
    if (
      action === 'choose' &&
      typeof name === 'string' &&
      name.length <= 255 &&
      name.trim() &&
      name !== '.' &&
      name !== '..' &&
      !/[\\/:\p{Cc}\u061c\u200b\u200e\u200f\u2028-\u202e\u2060\u2066-\u2069\ufeff]/u.test(name)
    )
      return name
  } catch (error) {
    if (error === 'cancelled') return
    if (error === 'busy') throw new Error('请先完成当前的文件选择。')
  }
  throw new Error('无法设置下载目录，请选择可写的本机文件夹。')
}

export async function start(
  sessionId: string,
  direction: Direction,
  path: string,
  update: (progress: Progress) => void,
) {
  if (!sessionId || !isTauri() || !validPath(path))
    throw new Error('需要有效的 SSH 会话和文件路径。')
  const requestId = crypto.randomUUID()
  const events = new Channel<unknown>()
  let remote: string | undefined
  events.onmessage = (event) => {
    if (!valid(event, requestId) || (remote && event.path !== remote)) return
    if (
      direction === 'download'
        ? event.path !== path
        : (event.path.slice(0, event.path.lastIndexOf('/')) || '/') !== path
    )
      return
    remote = event.path
    update(event)
  }
  try {
    const id = await invoke<unknown>('transfer_start', {
      request: { requestId, sessionId, direction, path },
      events,
    })
    if (id !== requestId) throw new Error()
    return requestId
  } catch (e) {
    const code = failure(e, requestId)
    if (code === 'cancelled') return
    throw new Error(errors.get(code) ?? '无法确认传输任务，请核对文件。')
  }
}
export async function control(sessionId: string, jobId: string, action: Action) {
  const requestId = crypto.randomUUID()
  try {
    await invoke('transfer_control', { request: { requestId, sessionId, jobId, action } })
  } catch (e) {
    throw new Error(errors.get(failure(e, requestId)) ?? '无法操作此任务，请检查连接和任务状态。')
  }
}
