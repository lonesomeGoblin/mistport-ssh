import { describe, it, expect } from 'vitest'
import { fixtureFiles } from '../src/features/files/fixtureFiles'
import { children, FileWorkspace, parentPath, sizeOf } from '../src/features/files/workspace'
import { highlight, language } from '../src/features/files/highlight'
import { fixtureQueue, useTransfers } from '../src/features/transfers/queue'
import { findRuns } from '../src/features/workbench/terminal'
import { columnWidths } from '../src/features/workbench/layout'

const root = '/var/www/app'
const server = root + '/server.js'

describe('文件工作区', () => {
  it('目录只列直接子项，折叠后从列表打开深层文件会重新展开祖先', () => {
    const files = new FileWorkspace(fixtureFiles(), root)
    expect(children(files.entries, root)).toHaveLength(10)
    expect(children(files.entries, root + '/src').map((item) => item.name)).toEqual([
      'main.ts',
      'App.vue',
    ])
    expect(children(files.entries, '/etc/nginx').map((item) => item.name)).toEqual([
      'nginx.conf',
      'conf.d',
    ])
    files.toggle('/var')
    expect(files.expanded.has('/var')).toBe(false)
    files.navigate(root + '/src/App.vue')
    expect(files.folder).toBe(root + '/src')
    expect(files.expanded.has('/var')).toBe(true)
    expect(files.selected.saved).toContain('Mistport Web')
    expect(parentPath('/')).toBe('/')
    expect(() => files.navigate('/missing')).toThrow()
    expect(files.current).toBe(root + '/src/App.vue')
  })
  it('同一工作区切目录保稿，另一个工作区内容隔离，空串可以保存和撤销', () => {
    const data = fixtureFiles()
    const a = new FileWorkspace(data, server)
    const b = new FileWorkspace(data, server)
    a.edit('')
    a.navigate(root)
    a.navigate(server)
    expect(a.selected.draft).toBe('')
    expect(sizeOf(a.selected)).toBe('0 B')
    expect(b.selected.draft).toBeUndefined()
    a.saveInMemory()
    a.edit('雾港')
    expect(sizeOf(a.selected)).toBe('6 B')
    a.revert()
    expect(a.selected.saved).toBe('')
    expect(b.selected.saved).toContain('createServer')
    expect(sizeOf(b.selected)).toMatch(/ B$/)
    a.edit('x'.repeat(2048))
    expect(sizeOf(a.selected)).toBe('2.0 KB')
    a.edit('')
    expect(a.selected.draft).toBeUndefined()
  })
  it('改名同步子路径与草稿，删除前保护未保存内容和根目录', () => {
    const files = new FileWorkspace(fixtureFiles(), server)
    files.edit('draft')
    files.rename(root, 'app2')
    const target = root + '2'
    expect(files.current).toBe(target + '/server.js')
    expect(files.selected.draft).toBe('draft')
    expect(files.expanded.has(target)).toBe(true)
    expect(() => files.remove(target)).toThrow('保存')
    files.revert()
    files.remove(target)
    expect(files.current).toBe('/var/www')
    expect(() => files.remove('/')).toThrow()
    expect(() => files.rename('/', 'root')).toThrow()
    expect(() => files.edit('')).toThrow()
    expect(sizeOf(files.selected)).toBe('—')
  })
  it('不覆盖同名文件，不允许把路径或控制字符用作文件名', () => {
    const files = new FileWorkspace(fixtureFiles())
    files.create(root, '新目录', null)
    files.create(root + '/新目录', 'readme', '文档')
    expect(() => files.create(root, '新目录', '')).toThrow()
    expect(() => files.create(server, 'x', '')).toThrow()
    expect(() => files.rename(server, 'package.json')).toThrow()
    for (const name of ['.', '..', 'a/b', 'a\\b', '\0', '\n', ' '])
      expect(() => files.create(root, name, null)).toThrow()
  })
  it('语法分段保留所有字符，长文本有界退回纯文本', () => {
    const source = Array.from(fixtureFiles().values()).join('\n') + '\n<script>alert(1)</script>'
    expect(
      highlight(source)
        .map((token) => token.text)
        .join(''),
    ).toBe(source)
    expect(highlight('x'.repeat(65537))).toHaveLength(1)
    expect(language(server)).toBe('JavaScript')
    expect(language('/etc/hosts')).toBe('Text')
  })
})

describe('终端查找、传输和布局', () => {
  it('查找按原文匹配大小写和特殊符号，不解释正则', () => {
    const { pieces, count } = findRuns(
      [
        ['err', 'Error[1]'],
        ['', ' error[1]'],
      ],
      'ERROR[1]',
    )
    expect(count).toBe(2)
    expect(pieces.map((piece) => piece.text).join('')).toBe('Error[1] error[1]')
    expect(pieces.filter((piece) => piece.match !== -1).map((piece) => piece.match)).toEqual([0, 1])
    expect(findRuns([['', '123']], '').count).toBe(0)
  })
  it('按主机与路径去重，等待和暂停仍计数，断开只暂停所属主机', () => {
    const q = useTransfers(fixtureQueue())
    const file = {
      hostId: 'c1',
      host: 'web',
      path: server,
      name: 'server.js',
      size: '1 B',
      folder: false,
    }
    expect(q.pending.value).toBe(2)
    expect(q.enqueue(file)).toBe(false)
    expect(q.enqueue({ ...file, hostId: 'c2', host: 'db' })).toBe(true)
    expect(q.pending.value).toBe(3)
    q.toggle(1)
    expect(q.tasks.value.find((item) => item.id === 1)?.status).toBe('paused')
    q.toggle(1)
    expect(q.tasks.value.find((item) => item.id === 1)?.status).toBe('downloading')
    q.pauseHost('c1')
    expect(q.tasks.value[0].status).toBe('queued')
    q.clear()
    expect(q.tasks.value).toHaveLength(3)
    for (const item of q.tasks.value) q.remove(item.id)
    expect(q.pending.value).toBe(0)
    expect(q.enqueue(file)).toBe(true)
    expect(q.tasks.value[0].status).toBe('downloading')
  })
  it('宽屏拖拽受中栏和收起状态约束，缩小时不覆盖用户偏好', () => {
    expect(columnWidths(1440, 1406, false, 0, 0)).toMatchObject({ treeWidth: 252, aiWidth: 308 })
    expect(columnWidths(1024, 990, false, 0, 0)).toMatchObject({ treeWidth: 214, treeMax: 260 })
    expect(columnWidths(1440, 1406, false, 500, 560).treeWidth).toBe(386)
    expect(columnWidths(1440, 1406, true, 550, 560).treeWidth).toBe(520)
    expect(columnWidths(1440, 1406, false, 5, 5)).toMatchObject({ treeWidth: 188, aiWidth: 240 })
  })
})
