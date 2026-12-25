import { invoke, isTauri } from '@tauri-apps/api/core'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { effectScope, nextTick, shallowRef } from 'vue'
import { readMonitor, type Reading } from '../src/gateways/monitor'
import { monitorSample } from '../src/features/monitor/metrics'
import { useMonitor } from '../src/features/monitor/useMonitor'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(), isTauri: vi.fn(() => true) }))
const base: Reading = {
  cpuTotal: 100,
  cpuIdle: 25,
  memTotal: 4096,
  memAvailable: 1024,
  diskTotal: 4096000,
  diskUsed: 1024000,
  rx: 32,
  tx: 20,
  gpu: null,
  uptime: 60,
  kernel: '6.8.0',
  processes: [{ pid: 1, name: '服务程序', cpu: 132.5, memory: 1024 }],
}
const next: Reading = { ...base, cpuTotal: 200, cpuIdle: 45, rx: 2080, tx: 1044, uptime: 62 }
function result(sample: unknown = base, override: object = {}, gate?: Promise<void>) {
  vi.mocked(invoke).mockImplementationOnce(async (_cmd, args) => {
    if (!args || !('request' in args) || !args.request || typeof args.request !== 'object')
      throw new Error('无效请求')
    if (gate) await gate
    return { ...args.request, sample, ...override }
  })
}
beforeEach(() => {
  vi.resetAllMocks()
  vi.useFakeTimers()
})
const scopes = new Set<ReturnType<typeof effectScope>>()
afterEach(() => {
  for (const scope of scopes) scope.stop()
  scopes.clear()
  vi.useRealTimers()
})

it('只接受原生同请求同会话的只读采样，拒绝无效值和不可信文本', async () => {
  result()
  expect(await readMonitor('id')).toEqual(base)
  expect(invoke).toHaveBeenCalledWith('monitor_read', {
    request: { sessionId: 'id', requestId: expect.any(String) },
  })
  result(base, { requestId: 'stale' })
  await expect(readMonitor('id')).rejects.toThrow('响应无效')
  result(base, { sessionId: 'other' })
  await expect(readMonitor('id')).rejects.toThrow('响应无效')
  for (const patch of [
    { memAvailable: 4097 },
    { diskUsed: -1 },
    { cpuIdle: 101 },
    { gpu: 101 },
    { uptime: -2.5 },
    { uptime: Infinity },
    { rx: Number.MAX_SAFE_INTEGER + 1 },
    { kernel: '行\n分隔' },
    { processes: [...base.processes, ...base.processes] },
    { processes: [{ ...base.processes[0], name: '注入\u202e' }] },
    { processes: [{ ...base.processes[0], cpu: Infinity }] },
    { unknown: 'field' },
    { tx: undefined },
  ]) {
    result({ ...base, ...patch })
    await expect(readMonitor('id')).rejects.toThrow('响应无效')
  }
  vi.mocked(invoke).mockRejectedValueOnce(new Error('untrusted'))
  await expect(readMonitor('id')).rejects.toThrow('监控不可用')
  vi.mocked(isTauri).mockReturnValueOnce(false)
  await expect(readMonitor('id')).rejects.toThrow('有效的 SSH 会话')
})
it('保留采样时间小数，跨秒刷新按实际间隔计算速率', async () => {
  const point = { ...next, uptime: 61.25 }
  result(point)
  const sample = await readMonitor('id')
  expect(sample.uptime).toBe(61.25)
  expect(monitorSample([{ ...base, uptime: 60.75 }, sample]).network).toMatchObject({
    download: '4',
    downloadUnit: 'KiB/s',
    upload: '2',
    uploadUnit: 'KiB/s',
  })
})
it('首帧缺失、算术差分、累计字段与真实历史趋势', () => {
  const first = monitorSample([base])
  expect(first.metrics.map((item) => item.value)).toEqual([null, null, 75, 25])
  expect(first.metrics[2].sub).toBe('3 MiB / 4 MiB')
  expect(first.network.download).toBe('不可用')
  expect(first.gpu).toBe('不可用')
  expect(first.processes[0]).toMatchObject({ memory: '1 MiB', cpu: 132.5 })
  const second = monitorSample([base, next])
  expect(second.metrics[0].value).toBe(80)
  expect(second.network).toMatchObject({
    download: '1',
    downloadUnit: 'KiB/s',
    upload: '512',
    uploadUnit: 'B/s',
    rx: [],
    tx: [],
  })
  const third = monitorSample([
    base,
    next,
    { ...next, cpuTotal: 300, cpuIdle: 95, uptime: 64, gpu: 0 },
  ])
  expect(third.metrics.map((item) => item.value)).toEqual([50, 0, 75, 25])
  expect(third.network.download).toBe('0')
  expect(third.metrics[0].trend).toHaveLength(2)
  expect(third.network.rx).toHaveLength(2)
  expect(third.metrics[1].trend).toBeUndefined()
})
it('采样重启、计数器回退与权限不足中断曲线，避免伪造零值', () => {
  const rollback = monitorSample([base, next, { ...next, uptime: 1, cpuTotal: 300, tx: 5 }])
  expect(rollback.network.rx).toEqual([])
  expect(rollback.network.upload).toBe('不可用')
  expect(rollback.metrics[0].value).toBeNull()
  const partial = monitorSample([
    base,
    next,
    { ...next, uptime: 65, rx: 0, memAvailable: null, cpuTotal: 220, cpuIdle: 100 },
  ])
  expect(partial.network.download).toBe('不可用')
  expect(partial.network.upload).toBe('0')
  expect(partial.metrics.map((item) => item.value)).toEqual([null, null, null, 25])
  expect(monitorSample([]).metrics.every((item) => item.value === null)).toBe(true)
})
function monitor(hidden = false) {
  const visibility = Object.assign(new EventTarget(), { hidden })
  const id = shallowRef('a')
  const scope = effectScope()
  scopes.add(scope)
  const view = scope.run(() => useMonitor(() => id.value, visibility))
  if (!view) throw new Error('作用域已销毁')
  function show(visible: boolean) {
    visibility.hidden = !visible
    visibility.dispatchEvent(new Event('visibilitychange'))
  }
  return { view, id, show, dispose: () => scope.stop() }
}
it('文档隐藏不采样，按 2 秒采集，失败后移除过时数据，再次显示从首帧开始', async () => {
  const { view, show, dispose } = monitor(true)
  await vi.advanceTimersByTimeAsync(3000)
  expect(invoke).not.toHaveBeenCalled()
  result()
  result(next)
  show(true)
  await vi.advanceTimersByTimeAsync(1999)
  expect(invoke).toHaveBeenCalledTimes(1)
  expect(view.available.value).toBe(true)
  await vi.advanceTimersByTimeAsync(1)
  expect(view.sample.value.metrics[0].value).toBe(80)
  vi.mocked(invoke).mockRejectedValueOnce(new Error('untrusted'))
  await vi.advanceTimersByTimeAsync(2000)
  expect(view.available.value).toBe(false)
  expect(view.status.value).toContain('不可用')
  expect(view.sample.value.processes).toEqual([])
  show(false)
  await vi.advanceTimersByTimeAsync(5000)
  expect(invoke).toHaveBeenCalledTimes(3)
  result(next)
  show(true)
  await vi.advanceTimersByTimeAsync(0)
  expect(view.sample.value.metrics[0].value).toBeNull()
  dispose()
  show(false)
  show(true)
  await vi.advanceTimersByTimeAsync(5000)
  expect(invoke).toHaveBeenCalledTimes(4)
  expect(vi.getTimerCount()).toBe(0)
})
it('慢请求、刷新和切换会话不重叠，拒绝迟到回包', async () => {
  let release!: () => void
  const gate = new Promise<void>((resolve) => {
    release = resolve
  })
  result(base, {}, gate)
  const { view, id, show } = monitor()
  await vi.advanceTimersByTimeAsync(6000)
  await view.refresh()
  show(false)
  show(true)
  id.value = 'b'
  await nextTick()
  expect(invoke).toHaveBeenCalledTimes(1)
  result({ ...next, kernel: '新会话' })
  release()
  await vi.advanceTimersByTimeAsync(0)
  expect(invoke).toHaveBeenCalledTimes(2)
  expect(invoke).toHaveBeenLastCalledWith('monitor_read', {
    request: { sessionId: 'b', requestId: expect.any(String) },
  })
  expect(view.sample.value.kernel).toBe('新会话')
  expect(view.sample.value.network.download).toBe('不可用')
})
