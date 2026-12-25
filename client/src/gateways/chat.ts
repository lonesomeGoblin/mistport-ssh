import { invoke, isTauri } from '@tauri-apps/api/core'
import type { Model } from '../features/assistant/models'

export interface Preview {
  readonly requestId: string
  readonly ticket: string
  readonly destination: string
  readonly model: string
  readonly prompt: string
  readonly redacted: boolean
}
const errors = new Map([
  ['invalid', '模型、接口地址或消息无效，请检查后重试。'],
  ['limit', '消息、模型名称或回复超过限制。'],
  ['sensitive', '检测到敏感内容，请移除凭据和私钥后重试。'],
  ['rejected', '服务拒绝了请求，请检查模型、凭据和访问权限。'],
  ['busy', '当前请求过多，请稍后再试。'],
  ['unavailable', '无法连接到模型服务，请检查地址和本机服务状态。'],
  ['protocol', '模型回复不完整或格式不受支持。'],
  ['cancelled', '请求已取消或授权已过期。'],
  ['timeout', '模型请求超时，已停止等待。'],
  ['credential', 'Windows 凭据不可用或密钥格式无效。'],
])
function record(v: unknown): v is Record<string, unknown> {
  return !!v && typeof v === 'object' && !Array.isArray(v)
}
function text(v: unknown, limit: number): v is string {
  return (
    typeof v === 'string' &&
    !!v.trim() &&
    new TextEncoder().encode(v).byteLength <= limit &&
    !/[\p{Cs}\u061c\u200b-\u200f\u2028-\u202e\u2060-\u206f\ufeff]/u.test(v) &&
    !Array.from(v).some((c) => /\p{Cc}/u.test(c) && !'\n\r\t'.includes(c))
  )
}
async function request(
  command: 'chat_prepare' | 'chat_send' | 'chat_cancel',
  data: { requestId: string } & Record<string, unknown>,
) {
  if (!isTauri()) throw new Error('仅桌面版可使用模型服务。')
  try {
    return await invoke<unknown>(command, { request: data })
  } catch (e) {
    const code =
      record(e) && e.requestId === data.requestId && typeof e.code === 'string' ? e.code : ''
    throw new Error(errors.get(code) ?? '无法确认模型请求的结果。')
  }
}
function matches(destination: unknown, model: Model): destination is string {
  if (typeof destination !== 'string') return false
  if (model.providerType === 'local') return destination === 'http://127.0.0.1:11434/api/chat'
  if (!URL.canParse(model.endpoint)) return false
  const url = new URL(model.endpoint)
  if (url.protocol !== 'https:' || url.username || url.password || url.search || url.hash)
    return false
  const base = url.pathname.replace(/\/+$/, '')
  url.pathname = base.endsWith('/chat/completions') ? base : base + '/chat/completions'
  return url.href === destination
}
export async function prepare(requestId: string, model: Model, prompt: string): Promise<Preview> {
  const value = await request('chat_prepare', {
    requestId,
    provider: model.providerType,
    endpoint: model.providerType === 'local' ? '' : model.endpoint,
    model: model.name,
    prompt,
  })
  if (
    !record(value) ||
    value.requestId !== requestId ||
    typeof value.ticket !== 'string' ||
    !/^[a-f0-9]{8}-[a-f0-9]{4}-4[a-f0-9]{3}-[89ab][a-f0-9]{3}-[a-f0-9]{12}$/.test(value.ticket) ||
    value.model !== model.name ||
    !matches(value.destination, model) ||
    !text(value.prompt, 16384) ||
    value.redacted !== (prompt !== value.prompt)
  )
    throw new Error('授权预览与请求不匹配，已阻止发送。')
  return Object.freeze({
    requestId,
    ticket: value.ticket,
    destination: value.destination,
    model: model.name,
    prompt: value.prompt,
    redacted: prompt !== value.prompt,
  })
}
export async function send(preview: Preview, manual = false) {
  const { requestId, ticket } = preview
  const result = await request('chat_send', { requestId, ticket, manual })
  if (
    !record(result) ||
    result.requestId !== requestId ||
    !text(result.reply, 65536) ||
    typeof result.credentialSaveFailed !== 'boolean'
  )
    throw new Error('回复无效或不属于当前请求。')
  return { reply: result.reply, credentialSaveFailed: result.credentialSaveFailed }
}
export async function cancel(requestId: string): Promise<void> {
  await request('chat_cancel', { requestId })
}
