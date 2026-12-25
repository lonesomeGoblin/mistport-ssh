import { invoke, isTauri } from '@tauri-apps/api/core'

export interface RemoteEntry {
  name: string
  kind: 'directory' | 'file' | 'other'
  size: number | null
  modified: number | null
  permissions: string
  revision: string | null
}
export type RemotePage =
  | { kind: 'directory'; path: string; entries: RemoteEntry[] }
  | { kind: 'text'; path: string; text: string; revision: string }

export type Change =
  | { kind: 'save'; path: string; revision: string; text: string }
  | { kind: 'create' | 'mkdir'; path: string }
  | { kind: 'rename'; path: string; revision: string; name: string }
  | { kind: 'remove'; path: string; revision: string }

function revision(value: unknown): value is string {
  return typeof value === 'string' && /^[0-9a-f]{64}$/.test(value)
}

const failures = new Map([
  ['invalid', '路径或请求无效，请检查文件名。'],
  ['denied', '没有权限读取此路径。'],
  ['missing', '远端路径不存在，请刷新目录。'],
  ['unsupported', '服务器未启用 SFTP，或此路径类型不支持预览。'],
  ['limit', '目录或文件过大。最多显示 4096 项，文本预览上限为 512 KiB。'],
  ['binary', '仅支持预览不含空字符的 UTF-8 文本。'],
  ['changed', '远端内容已变更，请核对后重新打开。'],
  ['unconfirmed', '未能确认操作结果，请先核对远端内容，勿直接重试。'],
  ['timeout', '读取超时，请检查连接后重试。'],
  ['protocol', '无法读取 SFTP 响应，请重试。'],
  ['unavailable', '会话已关闭或文件通道正忙，请稍后重试。'],
])
const encoder = new TextEncoder()
function record(value: unknown): value is Record<string, unknown> {
  return !!value && typeof value === 'object' && !Array.isArray(value)
}
function validName(name: unknown): name is string {
  return (
    typeof name === 'string' &&
    name.length > 0 &&
    name !== '.' &&
    name !== '..' &&
    !/[/\\\p{Cc}\p{Cs}\u061c\u200b-\u200f\u2028-\u202e\u2060-\u206f\ufeff]/u.test(name) &&
    encoder.encode(name).length <= 255
  )
}
export function validPath(path: unknown): path is string {
  if (typeof path !== 'string' || !path.startsWith('/') || encoder.encode(path).length > 4096)
    return false
  if (path === '/') return true
  const parts = path.slice(1).split('/')
  return parts.length <= 64 && parts.every(validName)
}
function nullableNumber(value: unknown): value is number | null {
  return value === null || (typeof value === 'number' && Number.isSafeInteger(value) && value >= 0)
}
function entry(value: unknown): value is RemoteEntry {
  return (
    record(value) &&
    Object.keys(value).length === 6 &&
    (value.kind === 'other' ? value.revision === null : revision(value.revision)) &&
    validName(value.name) &&
    (value.kind === 'directory' || value.kind === 'file' || value.kind === 'other') &&
    nullableNumber(value.size) &&
    nullableNumber(value.modified) &&
    (value.modified === null || value.modified <= 0xffffffff) &&
    typeof value.permissions === 'string' &&
    /^(?:—|[dlbcp?s-][rwxstST-]{9})$/.test(value.permissions)
  )
}

function validPage(value: unknown, path: string | null): value is RemotePage {
  if (
    !record(value) ||
    Object.keys(value).length !== (value.kind === 'text' ? 4 : 3) ||
    !validPath(value.path) ||
    (path !== null && value.path !== path)
  )
    return false
  if (value.kind === 'text')
    return (
      path !== null &&
      path !== '/' &&
      revision(value.revision) &&
      typeof value.text === 'string' &&
      !value.text.includes('\0') &&
      encoder.encode(value.text).length <= 512 * 1024
    )
  if (value.kind !== 'directory' || !Array.isArray(value.entries) || value.entries.length > 4096)
    return false
  const names = new Set<string>()
  let bytes = 0
  for (const item of value.entries) {
    if (!entry(item) || names.has(item.name)) return false
    names.add(item.name)
    bytes += encoder.encode(item.name).length
    if (bytes > 512 * 1024) return false
  }
  return true
}

export function browse(sessionId: string, path: string | null) {
  return request(sessionId, path)
}

let changes = 0
export function hasPendingChange() {
  return changes > 0
}
export async function mutate(sessionId: string, change: Change) {
  if (
    !validPath(change.path) ||
    change.path === '/' ||
    ('revision' in change && !revision(change.revision)) ||
    (change.kind === 'rename' && !validName(change.name)) ||
    (change.kind === 'save' &&
      (change.text.includes('\0') || encoder.encode(change.text).length > 512 * 1024))
  )
    throw new Error('文件修改请求无效。')
  const text = change.kind === 'save' || change.kind === 'create'
  const path = text ? change.path : change.path.slice(0, change.path.lastIndexOf('/')) || '/'
  changes++
  let page: RemotePage
  try {
    page = await request(sessionId, path, change)
  } finally {
    changes--
  }
  if (
    text !== (page.kind === 'text') ||
    (page.kind === 'text' && page.text !== (change.kind === 'save' ? change.text : ''))
  )
    throw new Error(failures.get('unconfirmed'))
  return page
}

async function request(
  sessionId: string,
  path: string | null,
  change?: Change,
): Promise<RemotePage> {
  if (!isTauri() || !sessionId || (path !== null && !validPath(path)))
    throw new Error('需要有效的 SSH 会话和远端路径。')
  const requestId = crypto.randomUUID()
  let result: unknown
  try {
    result = change
      ? await invoke<unknown>('sftp_mutate', { request: { requestId, sessionId, change } })
      : await invoke<unknown>('sftp_browse', { request: { requestId, sessionId, path } })
  } catch (error) {
    const code =
      record(error) && error.requestId === requestId && typeof error.code === 'string'
        ? error.code
        : ''
    if (change && (!failures.has(code) || code === 'protocol' || code === 'timeout'))
      throw new Error(failures.get('unconfirmed'))
    if (change && code === 'denied') throw new Error('无权修改该路径或目录非空。')
    if (change && code === 'unsupported') throw new Error('文件类型或服务器不支持此安全写入操作。')
    throw new Error(failures.get(code) ?? '无法读取远端内容，请检查连接。')
  }
  if (
    !record(result) ||
    result.sessionId !== sessionId ||
    result.requestId !== requestId ||
    !validPage(result.page, path)
  )
    throw new Error(change ? failures.get('unconfirmed') : '远端文件响应无效。')
  return result.page
}
