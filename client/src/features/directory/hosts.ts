import type { Host } from '../../domain/types'

export const groups = ['生产环境', '测试环境', '个人项目']
export const all = '全部连接'
export const favorites = '我的收藏'
export const recent = '最近使用'
export const scopes = [all, favorites, recent, ...groups]

export const authentication = {
  password: '密码',
  key: '私钥',
  agent: 'SSH Agent',
  cert: '证书',
}

export function authLabel(host: Host) {
  if (host.auth === 'key' && host.key.includes('ed25519')) return 'Ed25519'
  return authentication[host.auth]
}

export function login(host: Host) {
  return host.user + '@' + host.host + ':' + host.port
}

export function inScope(hosts: readonly Host[], scope: string) {
  if (scope === all) return hosts
  if (scope === favorites) return hosts.filter((host) => host.favorite)
  if (scope === recent) {
    return hosts
      .filter((host) => host.order > 0)
      .sort(byRecent)
      .slice(0, 5)
  }
  return hosts.filter((host) => host.group === scope)
}

function byRecent(a: Host, b: Host) {
  return b.order - a.order
}

export function filterHosts(hosts: readonly Host[], query: string, recentFirst: boolean) {
  const text = query.trim().toLowerCase()
  return hosts
    .filter((host) =>
      [host.name, host.host, host.group, host.user, host.tags, login(host)].some((value) =>
        value.toLowerCase().includes(text),
      ),
    )
    .sort(recentFirst ? byRecent : (a, b) => a.name.localeCompare(b.name))
}

export function jumpChoices(hosts: readonly Host[], id: string) {
  // A host already serving as a jump cannot take another hop itself.
  if (id && hosts.some((host) => host.jump === id)) return []
  return hosts.filter((host) => host.id !== id && !host.jump)
}

export function emptyHost(): Host {
  return {
    id: '',
    version: 0,
    name: '',
    group: '生产环境',
    host: '',
    port: '22',
    user: '',
    auth: 'password',
    key: '',
    jump: '',
    tags: '',
    cert: '',
    favorite: false,
    used: '',
    order: 0,
  }
}

type Validation = { valid: true; host: Host } | { valid: false; field: string; message: string }

function invalid(field: string, message: string): Validation {
  return { valid: false, field, message }
}

export function validateHost(
  draft: Host,
  hosts: readonly Host[],
  files: 'sample' | 'native' = 'sample',
): Validation {
  const name = draft.name.trim()
  const host = draft.host.trim()
  const user = draft.user.trim()
  const cert = files === 'sample' && draft.auth === 'cert' ? draft.cert.trim() : ''
  const key = files === 'sample' && (draft.auth === 'cert' || draft.auth === 'key') ? draft.key : ''
  const port = draft.port.trim() || '22'
  if (!name) return invalid('connName', '请填写连接名称')
  if (!host) return invalid('connHost', '请填写主机地址')
  if (!user) return invalid('connUser', '请填写用户名')
  if (!/^\d+$/.test(port) || Number(port) < 1 || Number(port) > 65535) {
    return invalid('connPort', '端口范围应为 1–65535')
  }
  if (
    hosts.some((other) => other.id !== draft.id && other.name.toLowerCase() === name.toLowerCase())
  ) {
    return invalid('connName', '已存在同名连接：' + name)
  }
  if (files === 'sample' && draft.auth === 'cert' && !cert)
    return invalid('connCert', '请填写证书文件路径')
  if (files === 'sample' && (draft.auth === 'key' || draft.auth === 'cert') && !key) {
    return invalid(draft.auth === 'key' ? 'connKey' : 'connCertKey', '请选择私钥文件')
  }
  if (draft.jump && !jumpChoices(hosts, draft.id).some((choice) => choice.id === draft.jump)) {
    return invalid('connJump', '请选择有效的单跳主机')
  }
  return {
    valid: true,
    host: {
      ...draft,
      name,
      host,
      user,
      port: String(Number(port)),
      key,
      cert,
      tags: draft.tags.trim(),
    },
  }
}
