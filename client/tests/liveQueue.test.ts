import { beforeEach, expect, it, vi } from 'vitest'
import { emptyHost } from '../src/features/directory/hosts'
import { useLiveQueue } from '../src/features/transfers/liveQueue'
import type { Terminal } from '../src/domain/types'
import { start } from '../src/gateways/transfer'

interface Call {
  request: { requestId: string; sessionId: string; path?: string }
  events?: { onmessage: (value: unknown) => void }
}
const ipc = vi.hoisted(() => vi.fn<(cmd: string, args: Call) => Promise<unknown>>())
vi.mock('@tauri-apps/api/core', () => ({ invoke: ipc, Channel: class {}, isTauri: () => true }))
const original = { ...emptyHost(), id: 'a', name: 'first', host: 'example.invalid' }
function terminal(sessionId: string): Terminal {
  return { id: sessionId, sessionId, ordinal: 1, label: sessionId, host: { ...original } }
}
function setup() {
  const tabs = [
    terminal('one'),
    { ...terminal('two'), host: { ...original, name: 'second', id: 'b' } },
  ]
  const notify = vi.fn(),
    show = vi.fn(),
    uploaded = vi.fn()
  const queue = useLiveQueue(() => tabs, notify, show, uploaded)
  return { tabs, notify, show, uploaded, ...queue }
}
beforeEach(() => {
  ipc
    .mockReset()
    .mockImplementation(async (cmd, { request }) =>
      cmd === 'transfer_start' ? request.requestId : null,
    )
})
function event(index: number, patch: object = {}) {
  const { events, request } = ipc.mock.calls[index][1]
  if (!events) throw Error()
  events.onmessage({
    jobId: request.requestId,
    status: 'paused',
    path: '/same',
    bytes: 10,
    total: 20,
    message: '已暂停',
    ...patch,
  })
}
it('同名任务按主机独立，拒绝越界、过期与错误任务回包', async () => {
  const queue = setup()
  for (const tab of queue.tabs) await queue.enqueue({ tab, direction: 'download', path: '/same' })
  for (const patch of [
    { jobId: 'other' },
    { path: '/other' },
    { bytes: 21 },
    { status: 'completed' },
    { message: 'untrusted' },
    { partialName: '../test' },
  ])
    event(0, patch)
  expect(queue.tasks.value).toHaveLength(0)
  event(0)
  event(1)
  expect(queue.pending.value).toBe(2)
  expect(queue.tasks.value.map((task) => task.host)).toEqual(['first', 'second'])
  event(0, { status: 'completed', bytes: 20, message: '传输完成' })
  event(0)
  expect(queue.pending.value).toBe(1)
  queue.clear()
  expect(queue.tasks.value.map((task) => task.host)).toEqual(['second'])
  await queue.remove(2)
  expect(ipc).toHaveBeenLastCalledWith('transfer_control', {
    request: expect.objectContaining({ sessionId: 'two', action: 'cancel' }),
  })
})
it('继续传输只匹配原路径，离线放弃上传绑定初始会话', async () => {
  const q = setup()
  await q.enqueue({ tab: q.tabs[0], direction: 'upload', path: '/' })
  event(0, { path: '/other/same' })
  expect(q.pending.value).toBe(0)
  event(0)
  q.tabs[0] = terminal('reconnected')
  q.tabs[0].host.favorite = true
  q.tabs[0].host.version++
  await q.toggle(1)
  expect(ipc).toHaveBeenLastCalledWith('transfer_control', {
    request: expect.objectContaining({ sessionId: 'reconnected', action: 'resume' }),
  })
  q.tabs[0].host.user = 'changed'
  await q.toggle(1)
  await q.remove(1)
  expect(ipc).toHaveBeenCalledTimes(2)
  await q.abandon(1)
  expect(ipc).toHaveBeenLastCalledWith('transfer_control', {
    request: expect.objectContaining({ sessionId: 'one', action: 'abandon' }),
  })
  event(0, { status: 'cancelled', message: '已放弃上传' })
  expect(q.uploaded).not.toHaveBeenCalled()
  expect(q.pending.value).toBe(0)
})
it('取消选择不创建任务，拒绝本地路径和不关联的外部错误', async () => {
  const q = setup()
  ipc.mockImplementationOnce(async (_, args) => {
    throw { requestId: args.request.requestId, code: 'cancelled' }
  })
  await q.enqueue({ tab: q.tabs[0], direction: 'upload', path: '/' })
  expect(q.show).not.toHaveBeenCalled()
  expect(q.notify).not.toHaveBeenCalled()
  await expect(start('one', 'download', 'C:/file', vi.fn())).rejects.toThrow('路径')
  ipc.mockRejectedValueOnce({ code: 'local', requestId: 'other', safeMessage: 'untrusted' })
  await expect(start('one', 'upload', '/', vi.fn())).rejects.toThrow('无法确认')
})
it('上传到目标目录后只刷新同一会话，失败事件不会触发刷新', async () => {
  const q = setup()
  await q.enqueue({ tab: q.tabs[0], direction: 'upload', path: '/docs' })
  event(0, { path: '/docs/same', bytes: 20, status: 'completed', message: '传输完成' })
  expect(q.uploaded).toHaveBeenCalledWith('one', '/docs/same')
  await q.enqueue({ tab: q.tabs[1], direction: 'upload', path: '/' })
  event(1, { status: 'failed', message: '目标已存在' })
  expect(q.uploaded).toHaveBeenCalledTimes(1)
  expect(q.notify).toHaveBeenCalledWith('目标已存在')
})
