import { verifyHost } from './verification'
import { invoke, isTauri } from '@tauri-apps/api/core'
import type { Host } from '../domain/types'

export interface Gateway {
  readonly fixture: boolean
  readonly verify?: typeof verifyHost
  initialHosts(): Host[] | Promise<Host[]>
  open(host: Host, signal: AbortSignal): Promise<void>
  save(host: Host): Host | Promise<Host>
}

const idPattern = /^[0-9a-f]{32}$/
const fields = {
  id: 'string',
  version: 'number',
  name: 'string',
  group: 'string',
  host: 'string',
  port: 'string',
  user: 'string',
  auth: 'string',
  key: 'string',
  jump: 'string',
  tags: 'string',
  cert: 'string',
  favorite: 'boolean',
  used: 'string',
  order: 'number',
} satisfies Record<keyof Host, string>

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

function isProfile(value: unknown): value is Host {
  if (!isRecord(value) || Object.keys(value).length !== Object.keys(fields).length) return false
  if (
    !Object.entries(fields).every(
      ([key, type]) => Object.hasOwn(value, key) && typeof value[key] === type,
    )
  )
    return false
  // Until native key selection is available, paths and key material never cross IPC.
  return (
    (value.auth === 'password' || value.auth === 'agent') &&
    value.key === '' &&
    value.cert === '' &&
    typeof value.id === 'string' &&
    typeof value.version === 'number' &&
    Number.isSafeInteger(value.version) &&
    (value.id === '' ? value.version === 0 : idPattern.test(value.id) && value.version > 0) &&
    (value.jump === '' ||
      (typeof value.jump === 'string' && idPattern.test(value.jump) && value.jump !== value.id)) &&
    typeof value.port === 'string' &&
    /^[1-9]\d{0,4}$/.test(value.port) &&
    Number(value.port) <= 65535 &&
    typeof value.order === 'number' &&
    Number.isSafeInteger(value.order) &&
    value.order >= 0 &&
    value.order <= 8.64e15
  )
}

function savedProfile(value: unknown): Host {
  if (!isProfile(value) || !value.id || value.used !== '') throw new Error('主机库返回了无效的配置')
  return value
}

export class DesktopGateway implements Gateway {
  readonly fixture = false
  readonly verify = verifyHost

  async initialHosts(): Promise<Host[]> {
    if (!isTauri()) throw new Error('需要桌面环境')
    const rows = await invoke<unknown>('profiles_list')
    if (!Array.isArray(rows)) throw new Error('主机列表无效')
    const hosts = rows.map(savedProfile)
    const byId = new Map(hosts.map((host) => [host.id, host]))
    if (
      byId.size !== hosts.length ||
      hosts.some((host) => host.jump && byId.get(host.jump)?.jump !== '')
    ) {
      throw new Error('主机标识或跳板配置无效')
    }
    return hosts
  }

  async open(): Promise<never> {
    throw new Error('请通过桌面指纹核验和登录窗口打开 SSH 终端')
  }

  async save(input: Host): Promise<Host> {
    if (!isTauri() || !isProfile(input)) throw new Error('无法保存主机配置')
    const saved = savedProfile(
      await invoke<unknown>('profiles_save', { input: { ...input, order: 0, used: '' } }),
    )
    if ((input.id && saved.id !== input.id) || saved.version !== input.version + 1) {
      throw new Error('主机库返回了不一致的标识或版本')
    }
    return saved
  }
}
