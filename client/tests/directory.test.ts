import { describe, it, expect } from 'vitest'
import type { Host } from '../src/domain/types'
import {
  all,
  authLabel,
  emptyHost,
  favorites,
  filterHosts,
  inScope,
  jumpChoices,
  login,
  recent,
  validateHost,
} from '../src/features/directory/hosts'

function host(id: string, overrides: Partial<Host> = {}): Host {
  return {
    ...emptyHost(),
    id,
    name: 'server-' + id,
    host: 'node-' + id + '.example',
    user: 'operator',
    ...overrides,
  }
}

describe('B01–B02 主机目录', () => {
  const data = [2, 1, 6, 3, 4, 5, 0].map((order) =>
    host(String(order), { order, favorite: order === 2, tags: order === 1 ? 'alpha' : '' }),
  )
  it('独立统计每个范围，最近范围排除无历史主机、只保留最新五个', () => {
    expect(inScope(data, all)).toHaveLength(7)
    expect(inScope(data, recent).map((row) => row.order)).toEqual([6, 5, 4, 3, 2])
    expect(inScope(data, favorites).map((row) => row.id)).toEqual(['2'])
    expect(inScope(data, '生产环境')).toHaveLength(7)
    expect(inScope(data, '测试环境')).toHaveLength(0)
  })
  it('按范围搜索用户名、地址、端口、名称、分组和标签，排序不影响原数据', () => {
    expect(filterHosts(data, '  OPERATOR@NODE-1.example:22 ', false)).toEqual([data[1]])
    expect(filterHosts(data, 'SERVER-6', false)).toEqual([data[2]])
    expect(filterHosts(data, ' ALPHA ', false)).toEqual([data[1]])
    expect(filterHosts(inScope(data, recent), 'alpha', false)).toEqual([])
    expect(filterHosts(data, '生产环境', false)[0].order).toBe(0)
    expect(filterHosts(data, 'operator', true)[0].order).toBe(6)
    expect(data[0].order).toBe(2)
  })
})

describe('B04 表单', () => {
  const first = host('first')
  const child = host('child', { jump: first.id })
  const hosts = [first, child]
  it.each(['0', '-2', '1.2', '65536', '22a', '1e2', '0x16'])('拒绝非法端口 %s', (port) => {
    expect(validateHost(host('new', { port }), hosts)).toMatchObject({
      valid: false,
      field: 'connPort',
    })
  })
  it.each(['', '1', '65535'])('接受边界端口并补全默认值 %s', (port) => {
    expect(validateHost(host('new', { port }), hosts)).toMatchObject({
      valid: true,
      host: { port: port || '22' },
    })
  })
  it.each([
    [{ name: ' ' }, 'connName'],
    [{ name: '  SERVER-FIRST' }, 'connName'],
    [{ user: '' }, 'connUser'],
    [{ host: '   ' }, 'connHost'],
    [{ auth: 'key' }, 'connKey'],
    [{ auth: 'cert', key: 'local' }, 'connCert'],
    [{ auth: 'cert', cert: 'local.pub' }, 'connCertKey'],
  ] satisfies [Partial<Host>, string][])('校验要求 %o', (patch, field) => {
    expect(validateHost(host('new', patch), hosts)).toMatchObject({ valid: false, field })
  })
  it('编辑同一主机允许原名，切换认证后丢弃失效路径，不改动输入', () => {
    const draft = { ...first, key: 'local', cert: 'cert.pub', name: ' server-first ' }
    expect(validateHost(draft, hosts)).toEqual({ valid: true, host: first })
    expect(draft.key).toBe('local')
    expect(authLabel(first)).toBe('密码')
    expect(authLabel(host('a', { auth: 'key', key: 'id_ed25519' }))).toBe('Ed25519')
    expect(login(first)).toBe('operator@node-first.example:22')
  })
  it('排除自身、跳板循环、级联跳板和已移除的主机', () => {
    expect(jumpChoices(hosts, first.id)).toEqual([])
    expect(jumpChoices(hosts, child.id)).toEqual([first])
    expect(validateHost(child, hosts).valid).toBe(true)
    for (const jump of [child.id, 'missing']) {
      expect(validateHost({ ...child, jump }, hosts).valid).toBe(false)
    }
    expect(validateHost({ ...first, jump: child.id }, hosts).valid).toBe(false)
  })
})

it('普通桌面仅登记认证方式，文件选择在原生登录环节完成', () => {
  for (const auth of ['key', 'cert'] as const) {
    const value = host('one', { auth, key: 'sample', cert: 'example' })
    expect(validateHost(value, [], 'native')).toEqual({
      valid: true,
      host: { ...value, key: '', cert: '' },
    })
    expect(validateHost({ ...value, key: '', cert: '' }, [])).toMatchObject({ valid: false })
  }
})
