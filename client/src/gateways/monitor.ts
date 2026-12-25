import { invoke, isTauri } from '@tauri-apps/api/core'

const counters = [
  'cpuTotal',
  'cpuIdle',
  'memTotal',
  'memAvailable',
  'diskTotal',
  'diskUsed',
  'rx',
  'tx',
] as const
interface ProcessSample {
  pid: number
  name: string
  cpu: number
  memory: number
}
export interface Reading extends Record<(typeof counters)[number], number | null> {
  uptime: number | null
  gpu: number | null
  kernel: string | null
  processes: ProcessSample[]
}

function record(value: unknown): value is Record<string, unknown> {
  return !!value && typeof value === 'object' && !Array.isArray(value)
}
function count(value: unknown): value is number {
  return typeof value === 'number' && Number.isSafeInteger(value) && value >= 0
}
function label(value: unknown): value is string {
  return (
    typeof value === 'string' &&
    value.length <= 256 &&
    !!value.trim() &&
    !/[\p{Cc}\p{Cs}\u061c\u200b-\u200f\u2028-\u202e\u2060-\u206f\ufeff]/u.test(value)
  )
}
function processSample(item: unknown): item is ProcessSample {
  return (
    record(item) &&
    Object.keys(item).length === 4 &&
    count(item.pid) &&
    item.pid > 0 &&
    item.pid <= 0xffffffff &&
    label(item.name) &&
    count(item.memory) &&
    typeof item.cpu === 'number' &&
    Number.isFinite(item.cpu) &&
    item.cpu >= 0 &&
    item.cpu <= Number.MAX_SAFE_INTEGER
  )
}
function reading(sample: unknown): sample is Reading {
  if (!record(sample) || Object.keys(sample).length !== counters.length + 4) return false
  if (
    sample.uptime !== null &&
    !(
      typeof sample.uptime === 'number' &&
      sample.uptime >= 0 &&
      sample.uptime <= Number.MAX_SAFE_INTEGER
    )
  )
    return false
  if (!counters.every((key) => sample[key] === null || count(sample[key]))) return false
  for (const [part, total] of [
    [sample.cpuIdle, sample.cpuTotal],
    [sample.memAvailable, sample.memTotal],
    [sample.diskUsed, sample.diskTotal],
  ]) {
    if (count(part) && count(total) && part > total) return false
  }
  if (
    sample.gpu !== null &&
    !(typeof sample.gpu === 'number' && sample.gpu >= 0 && sample.gpu <= 100)
  )
    return false
  if (sample.kernel !== null && !label(sample.kernel)) return false
  const list = sample.processes
  return (
    Array.isArray(list) &&
    list.length <= 32 &&
    list.every(processSample) &&
    new Set(list.map((item) => item.pid)).size === list.length
  )
}

export async function readMonitor(sessionId: string): Promise<Reading> {
  if (!sessionId || !isTauri()) throw new Error('需要有效的 SSH 会话。')
  const requestId = crypto.randomUUID()
  let response: unknown
  try {
    response = await invoke<unknown>('monitor_read', { request: { sessionId, requestId } })
  } catch {
    throw new Error('监控不可用，请检查连接及读取权限。')
  }
  if (
    !record(response) ||
    response.requestId !== requestId ||
    response.sessionId !== sessionId ||
    !reading(response.sample)
  )
    throw new Error('监控采样响应无效。')
  return response.sample
}
