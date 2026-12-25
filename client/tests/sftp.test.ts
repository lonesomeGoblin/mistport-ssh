import { expect, vi, it, beforeEach } from 'vitest'
import { invoke, isTauri } from '@tauri-apps/api/core'
import { browse, mutate } from '../src/gateways/sftp'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(), isTauri: vi.fn(() => true) }))
const sessionId = crypto.randomUUID()
const revision = 'a'.repeat(64)
const file = {
  revision,
  name: '报告.txt',
  kind: 'file',
  size: 16,
  modified: 42,
  permissions: '-rw-r--r--',
}
const page = { kind: 'directory', path: '/资料', entries: [file] }
beforeEach(() => vi.resetAllMocks())
function reply(payload: unknown, extra: object = {}, fail = false) {
  vi.mocked(invoke).mockImplementationOnce(async (_cmd, args) => {
    const request = args && 'request' in args ? args.request : undefined
    if (!request || typeof request !== 'object' || !('requestId' in request)) throw new Error()
    const result = { requestId: request.requestId, sessionId, page: payload, ...extra }
    if (fail) throw result
    return result
  })
}
it('仅通过当前会话读取远端主目录和 UTF-8 正文', async () => {
  reply(page)
  expect(await browse(sessionId, null)).toEqual(page)
  expect(invoke).toHaveBeenCalledWith('sftp_browse', {
    request: { requestId: expect.any(String), sessionId, path: null },
  })
  const text = { kind: 'text', revision, path: '/资料/报告.txt', text: '本月\r\n' }
  reply(text)
  expect(await browse(sessionId, text.path)).toEqual(text)
})
it('拒绝不完整、越界和有歧义的路径，浏览器无读取权限', async () => {
  for (const path of [
    '',
    'relative',
    '/..',
    '//x',
    '/a/',
    '/./x',
    '/a\\b',
    '/a\0b',
    '/\u202eb',
    '/a\nb',
    '/中'.repeat(65),
    '/' + '文'.repeat(86),
  ]) {
    await expect(browse(sessionId, path)).rejects.toThrow()
  }
  vi.mocked(isTauri).mockReturnValue(false)
  await expect(browse(sessionId, '/')).rejects.toThrow()
  expect(invoke).not.toHaveBeenCalled()
})
it('拒绝跨请求和跨会话结果、目录冒名及异常元数据', async () => {
  for (const extra of [{ sessionId: crypto.randomUUID() }, { requestId: 'other' }]) {
    reply(page, extra)
    await expect(browse(sessionId, null)).rejects.toThrow('响应无效')
  }
  for (const entries of [
    [file, file],
    [{ ...file, name: '../x' }],
    [{ ...file, modified: Infinity }],
    [{ ...file, size: -2 }],
    [{ ...file, permissions: 'bad' }],
    Array(4097).fill(file),
  ]) {
    reply({ ...page, entries })
    await expect(browse(sessionId, null)).rejects.toThrow('响应无效')
  }
  reply(page)
  await expect(browse(sessionId, '/other')).rejects.toThrow('响应无效')
})
it('拒绝非文本及字节超限内容，外部错误只按请求映射', async () => {
  for (const text of ['a\0b', '文'.repeat(180000)]) {
    reply({ kind: 'text', revision, path: '/x', text })
    await expect(browse(sessionId, '/x')).rejects.toThrow('响应无效')
  }
  reply(null, { code: 'denied', safeMessage: 'untrusted' }, true)
  await expect(browse(sessionId, '/')).rejects.toThrow('没有权限读取此路径。')
  reply(null, { requestId: 'wrong', code: 'denied' }, true)
  await expect(browse(sessionId, '/')).rejects.toThrow('无法读取远端内容')
})
it('写入只接受同一文件回读，变更目录只接受原父目录', async () => {
  const change = { kind: 'save' as const, path: '/资料/报告.txt', text: '内容', revision }
  const saved = { ...change, kind: 'text', revision: 'b'.repeat(64) }
  reply(saved)
  expect(await mutate(sessionId, change)).toEqual(saved)
  expect(invoke).toHaveBeenCalledWith('sftp_mutate', {
    request: { sessionId, requestId: expect.any(String), change },
  })
  reply({ ...saved, text: '旧值' })
  await expect(mutate(sessionId, change)).rejects.toThrow('核对')
  reply(page)
  expect(await mutate(sessionId, { kind: 'remove', path: change.path, revision })).toEqual(page)
  reply(page)
  await expect(mutate(sessionId, { kind: 'mkdir', path: '/x' })).rejects.toThrow('核对')
})
it('拒绝越界改名、缺失版本和超大写入，失去回执不重放', async () => {
  const path = '/x'
  await expect(
    mutate(sessionId, { kind: 'rename', path, revision, name: '../x' }),
  ).rejects.toThrow()
  await expect(mutate(sessionId, { kind: 'remove', path, revision: 'no' })).rejects.toThrow()
  await expect(
    mutate(sessionId, { kind: 'save', path, revision, text: '文'.repeat(180000) }),
  ).rejects.toThrow()
  reply(null, { code: 'unconfirmed' }, true)
  await expect(mutate(sessionId, { kind: 'create', path })).rejects.toThrow('勿直接重试')
  expect(invoke).toHaveBeenCalledTimes(1)
})
