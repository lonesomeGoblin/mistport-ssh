import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { effectScope, nextTick, shallowReactive } from 'vue'
import { useRemoteTree } from '../src/features/files/remoteTree'
import { emptyHost } from '../src/features/directory/hosts'
import { browse, mutate, type RemoteEntry, type RemotePage } from '../src/gateways/sftp'
import {
  createRemoteDrafts,
  editedText,
  remoteSize,
  remoteTime,
  useRemoteFiles,
} from '../src/features/files/remoteFiles'

vi.mock('../src/gateways/sftp', () => ({ browse: vi.fn(), mutate: vi.fn() }))
const read = vi.mocked(browse)
const write = vi.mocked(mutate)
const directory: RemotePage = { kind: 'directory', path: '/home', entries: [] }
const path = '/home/示例.txt'
function document(text = '原文', revision = '1'): RemotePage {
  return { kind: 'text', text, revision, path }
}
function deferred() {
  let release!: (value: RemotePage) => void
  const result = new Promise<RemotePage>((resolve) => {
    release = resolve
  })
  return { result, release }
}
const scopes = new Set<ReturnType<typeof effectScope>>()
function panel(visible = true, drafts = createRemoteDrafts()) {
  const props = shallowReactive({ sessionId: 'first', workspaceId: 'a', visible, drafts })
  const scope = effectScope()
  scopes.add(scope)
  const navigated = vi.fn()
  const files = scope.run(() => useRemoteFiles(props, navigated))
  if (!files) throw new Error('作用域已销毁')
  return { props, navigated, files, close: () => scope.stop() }
}
beforeEach(() => {
  vi.resetAllMocks()
  read.mockResolvedValue(directory)
})
afterEach(() => {
  for (const scope of scopes) scope.stop()
  scopes.clear()
})

it('不可见时不读取，显示后刷新原路径，合并重复导航并忽略旧响应', async () => {
  const { props, navigated, files } = panel(false)
  await files.open(path)
  expect(read).not.toHaveBeenCalled()
  const old = deferred()
  read.mockReturnValueOnce(old.result)
  props.visible = true
  await nextTick()
  expect(read).toHaveBeenCalledWith('first', null)
  await files.open('/other')
  await files.open(path)
  props.visible = false
  await nextTick()
  props.visible = true
  await nextTick()
  expect(read).toHaveBeenCalledTimes(1)
  read.mockResolvedValueOnce(document())
  old.release(directory)
  await old.result
  await nextTick()
  expect(read).toHaveBeenLastCalledWith('first', path)
  expect(navigated.mock.calls).toEqual([[document()]])
  expect(files.page.value).toEqual(document())
})
it('切换身份后不接收旧会话响应或草稿，断开后仅相同身份恢复', async () => {
  const { files, props, close } = panel()
  await nextTick()
  read.mockResolvedValueOnce(document())
  await files.open(path)
  files.edit('本地')
  const old = deferred()
  read.mockReturnValueOnce(old.result)
  const loading = files.open(path)
  props.sessionId = 'second'
  props.workspaceId = 'b'
  await nextTick()
  old.release(document('另一台主机'))
  await loading
  expect(files.page.value).toEqual(directory)
  expect(files.draftPaths.value).toEqual([])
  close()
  const next = panel(true, props.drafts)
  await nextTick()
  expect(next.files.draftPaths.value).toEqual([path])
  read.mockRejectedValueOnce(new Error('文件不存在'))
  await next.files.open(path)
  expect(next.files.error.value).toBe('文件不存在')
  expect(next.files.draft.value?.text).toBe('本地')
  expect(next.files.draft.value?.original).toEqual(document())
  await next.files.save()
  expect(write).not.toHaveBeenCalled()
})
it('保存中继续输入保留新草稿，下一次保存基于已重读版本', async () => {
  const { files } = panel()
  await nextTick()
  read.mockResolvedValueOnce(document())
  await files.open(path)
  files.edit('第一版')
  const pending = deferred()
  write.mockReturnValueOnce(pending.result)
  const saving = files.save()
  await files.save()
  expect(write.mock.calls).toEqual([
    ['first', { kind: 'save', path, text: '第一版', revision: '1' }],
  ])
  files.edit('第二版')
  pending.release(document('第一版', '2'))
  await saving
  expect(files.draft.value).toEqual({ original: document('第一版', '2'), text: '第二版' })
  write.mockResolvedValueOnce(document('第二版', '3'))
  await files.save()
  expect(write).toHaveBeenLastCalledWith('first', {
    kind: 'save',
    path,
    text: '第二版',
    revision: '2',
  })
  expect(files.saved.value).toBe(true)
  expect(files.draftPaths.value).toEqual([])
  files.edit('第三版')
  files.revert()
  expect(files.draft.value).toBeUndefined()
  expect(files.page.value).toEqual(document('第二版', '3'))
})
it('在途保存期间改回旧原文仍是一次编辑，隐藏和重新进入后保留', async () => {
  const { files, props } = panel()
  await nextTick()
  read.mockResolvedValueOnce(document())
  await files.open(path)
  files.edit('已发送')
  const pending = deferred()
  write.mockReturnValueOnce(pending.result)
  const saving = files.save()
  files.edit('原文')
  props.visible = false
  await nextTick()
  pending.release(document('已发送', '2'))
  await saving
  expect(files.page.value).toBeUndefined()
  read.mockResolvedValueOnce(document('已发送', '2'))
  props.visible = true
  await nextTick()
  await nextTick()
  expect(files.draft.value).toEqual({ original: document('已发送', '2'), text: '原文' })
  expect(files.conflict.value).toBe(false)
})
it('权限失败、重读不符和远端冲突时保留草稿与原文并阻止覆盖', async () => {
  const { files } = panel()
  await nextTick()
  read.mockResolvedValueOnce(document())
  await files.open(path)
  files.edit('')
  write.mockRejectedValueOnce(new Error('没有权限'))
  await files.save()
  expect(files.error.value).toBe('没有权限')
  expect(files.draft.value?.text).toBe('')
  write.mockResolvedValueOnce(document('其他内容', '2'))
  await files.save()
  expect(files.error.value).toContain('重读')
  expect(files.saved.value).toBe(false)
  read.mockResolvedValueOnce(document('其他内容', '2'))
  await files.open(path)
  expect(files.conflict.value).toBe(true)
  expect(files.draft.value).toEqual({ original: document(), text: '' })
  await files.save()
  expect(write).toHaveBeenCalledTimes(2)
  files.revert()
  expect(files.page.value).toEqual(document('其他内容', '2'))
  expect(files.draftPaths.value).toEqual([])
})
it('禁止移动或删除未保存草稿所在目录，其他操作仅在远端成功后更新', async () => {
  const { files } = panel()
  await nextTick()
  read.mockResolvedValueOnce(document())
  await files.open(path)
  files.edit('本地内容')
  await files.open('/')
  await files.change({ kind: 'remove', path: '/home', revision: '1' })
  await files.change({ kind: 'rename', path: '/other', name: 'home', revision: '1' })
  await files.change({ kind: 'create', path })
  expect(write).not.toHaveBeenCalled()
  expect(files.error.value).toContain('草稿')
  write.mockRejectedValueOnce(new Error('已存在'))
  await files.change({ kind: 'mkdir', path: '/other' })
  expect(files.error.value).toBe('已存在')
  expect(files.page.value).toEqual(directory)
  write.mockResolvedValueOnce({ ...directory, path: '/' })
  await files.change({ kind: 'rename', path: '/other', name: 'new', revision: '2' })
  expect(files.path.value).toBe('/')
  expect(files.error.value).toBe('')
})
it('关闭窗口前按所有身份检测待处理的草稿，包括空文本', async () => {
  const drafts = createRemoteDrafts()
  const first = panel(true, drafts)
  const second = panel(true, drafts)
  second.props.workspaceId = 'b'
  await nextTick()
  read.mockResolvedValueOnce(document())
  await first.files.open(path)
  read.mockResolvedValueOnce(document())
  await second.files.open(path)
  expect(drafts.dirty).toBe(false)
  first.files.edit('')
  second.files.edit('编辑')
  first.files.revert()
  expect(drafts.dirty).toBe(true)
  second.files.revert()
  expect(drafts.dirty).toBe(false)
})

it('独立读取子目录，树与保存共用单个通道，保留保存期间的新输入', async () => {
  const { files, navigated } = panel()
  await nextTick()
  read.mockResolvedValueOnce(document())
  await files.open(path)
  files.edit('另存')
  const pending = deferred()
  read.mockReturnValueOnce(pending.result)
  const listing = files.listBranch('/home/folder')
  expect(files.listingPath.value).toBe('/home/folder')
  expect(files.listBranch('/home/other')).toBeUndefined()
  write.mockResolvedValueOnce(document('另存', '2'))
  const saving = files.save()
  files.edit('新输入')
  expect(write).not.toHaveBeenCalled()
  expect(files.page.value).toEqual(document())
  pending.release({ kind: 'directory', path: '/home/folder', entries: [] })
  expect(await listing).toEqual([])
  await saving
  expect(write).toHaveBeenCalledTimes(1)
  expect(navigated.mock.calls).toEqual([[directory], [document()], [document('另存', '2')]])
  expect(files.draft.value?.text).toBe('新输入')
  expect(files.listingPath.value).toBeUndefined()
})

it('面板导航使未完成的树展开失效，隐藏时不会发送排队的保存', async () => {
  const { files, props } = panel()
  await nextTick()
  const first = deferred()
  read.mockReturnValueOnce(first.result)
  const listing = files.listBranch('/home/folder')
  read.mockResolvedValueOnce(document())
  await files.open(path)
  first.release({ kind: 'directory', path: '/home/folder', entries: [] })
  expect(await listing).toBeUndefined()
  await nextTick()
  expect(files.page.value).toEqual(document())
  const second = deferred()
  read.mockReturnValueOnce(second.result)
  files.edit('草稿')
  const load = files.listBranch('/home')
  const saving = files.save()
  props.visible = false
  await nextTick()
  second.release(directory)
  expect(await load).toBeUndefined()
  await saving
  expect(write).not.toHaveBeenCalled()
  expect(props.drafts.dirty).toBe(true)
})

it('展开与折叠不改中栏，保留完整路径和各行独立版本，不接收失效回包', async () => {
  const active = shallowReactive({
    id: 'a',
    sessionId: 'one',
    host: emptyHost(),
    label: '测试',
    ordinal: 1,
    stopped: false,
  })
  const scope = effectScope()
  scopes.add(scope)
  const notify = vi.fn()
  const tree = scope.run(() =>
    useRemoteTree(
      () => [active],
      () => active,
      createRemoteDrafts(),
      notify,
    ),
  )
  if (!tree) throw new Error('作用域已销毁')
  const file: RemoteEntry = {
    kind: 'file',
    name: 'hello',
    revision: 'v1',
    size: 1,
    modified: 0,
    permissions: '-rw-r--r--',
  }
  const folder: RemoteEntry = { ...file, kind: 'directory', name: 'folder', revision: 'dir' }
  tree.record('one', { ...directory, entries: [file, folder] })
  await tree.toggle('/home/folder', async () => [{ ...file, revision: 'v2' }])
  expect(tree.branch.value?.path).toBe('/home')
  expect(tree.metadata.value.get('/home/hello')?.revision).toBe('v1')
  expect(tree.metadata.value.get('/home/folder/hello')?.revision).toBe('v2')
  expect(tree.treeFiles.value.has('/home/folder/hello')).toBe(true)
  const noRead = vi.fn()
  await tree.toggle('/home/folder', noRead)
  expect(noRead).not.toHaveBeenCalled()
  expect(tree.treeFiles.value.has('/home/folder/hello')).toBe(false)
  const late = tree.toggle('/home/folder', async () => [file])
  tree.record('one', document())
  await late
  expect(tree.branch.value?.path).toBe(path)
  expect(tree.treeFiles.value.has('/home/folder/hello')).toBe(false)
  active.stopped = true
  await nextTick()
  expect(tree.branch.value).toBeUndefined()
  expect(tree.treeFiles.value.size).toBe(0)
  expect(notify).not.toHaveBeenCalled()
})

it('编辑不破坏换行符，元数据不伪造缺失值', () => {
  expect(editedText('原\r\n文\r\n', '改\n文\n')).toEqual('改\r\n文\r\n')
  expect(editedText('a\r\nb\nc', 'a\nB\nc')).toEqual('a\r\nB\nc')
  expect(editedText('a\rb', 'a\nb')).toEqual('a\rb')
  expect(editedText('a\nb', '')).toEqual('')
  expect(remoteSize(null)).toBe('—')
  expect(remoteSize(0)).toBe('0 B')
  expect(remoteSize(1536)).toBe('1.5 KB')
  expect(remoteSize(1024 ** 4)).toBe('1.0 TB')
  expect(remoteTime(null)).toBe('—')
  expect(remoteTime(0)).toMatch(/^\d{4}-\d\d-\d\d \d\d:\d\d$/)
})
