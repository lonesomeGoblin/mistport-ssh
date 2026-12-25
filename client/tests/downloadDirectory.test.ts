import { beforeEach, expect, it, vi } from 'vitest'
import { downloadDirectory } from '../src/gateways/transfer'

const { invoke, desktop } = vi.hoisted(() => ({ invoke: vi.fn(), desktop: vi.fn() }))
vi.mock('@tauri-apps/api/core', () => ({ invoke, isTauri: desktop, Channel: class {} }))

beforeEach(() => {
  invoke.mockReset()
  desktop.mockReturnValue(true)
})

it('目录命令不传本地路径，选择和恢复分别确认', async () => {
  invoke.mockResolvedValueOnce('本机目录').mockResolvedValueOnce(null)
  await expect(downloadDirectory('choose')).resolves.toBe('本机目录')
  await expect(downloadDirectory('reset')).resolves.toBe('')
  expect(invoke.mock.calls).toEqual([
    ['download_directory', { action: 'choose' }],
    ['download_directory', { action: 'reset' }],
  ])
})

it('普通浏览器不能调用本机目录接口', async () => {
  desktop.mockReturnValue(false)
  await expect(downloadDirectory('choose')).rejects.toThrow('桌面应用')
  expect(invoke).not.toHaveBeenCalled()
})

it('取消不修改选择，冲突和错误只显示本地消息', async () => {
  invoke
    .mockRejectedValueOnce('cancelled')
    .mockRejectedValueOnce('busy')
    .mockRejectedValueOnce('private')
  await expect(downloadDirectory('choose')).resolves.toBeUndefined()
  await expect(downloadDirectory('reset')).rejects.toThrow('请先完成')
  await expect(downloadDirectory('choose')).rejects.toThrow('无法设置下载目录')
})

it.each([
  null,
  {},
  '',
  '..',
  'C:\\folder',
  '/folder',
  'name\u202e',
  '\ufeff',
  ' \u200b',
  'test\u200f',
  '\u2066dir',
  'x'.repeat(256),
])('拒绝无效或含路径的选择结果 %#', async (result) => {
  invoke.mockResolvedValueOnce(result)
  await expect(downloadDirectory('choose')).rejects.toThrow('无法设置下载目录')
})
