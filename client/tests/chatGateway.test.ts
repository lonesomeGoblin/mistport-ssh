import { beforeEach, expect, it, vi } from 'vitest'
import { invoke, isTauri } from '@tauri-apps/api/core'
import { prepare, send, cancel } from '../src/gateways/chat'
import type { Model } from '../src/features/assistant/models'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(), isTauri: vi.fn() }))
const model: Model = {
  id: 'local',
  provider: '本地',
  providerType: 'local',
  name: 'example',
  context: '',
  tags: [],
  size: '',
  status: '',
  endpoint: '本机',
}
const api: Model = { ...model, providerType: 'api', endpoint: 'https://api.example.com/v1/' }
const requestId = crypto.randomUUID()
const ticket = crypto.randomUUID()
const raw = 'test input'
const preview = {
  requestId,
  ticket,
  destination: 'http://127.0.0.1:11434/api/chat',
  model: model.name,
  prompt: raw,
  redacted: false,
}
beforeEach(() => {
  vi.resetAllMocks()
  vi.mocked(isTauri).mockReturnValue(true)
})

it('sends only the reviewed ticket and preserves the answer on storage failure', async () => {
  const data = {
    ...preview,
    destination: 'https://api.example.com/v1/chat/completions',
    prompt: '[已脱敏]',
    redacted: true,
  }
  vi.mocked(invoke)
    .mockResolvedValueOnce(data)
    .mockResolvedValueOnce({ requestId, reply: 'hello', credentialSaveFailed: true })
  const approved = await prepare(requestId, api, raw)
  expect(Object.isFrozen(approved)).toBe(true)
  expect(approved.prompt).toBe(data.prompt)
  await expect(send(approved, true)).resolves.toEqual({
    reply: 'hello',
    credentialSaveFailed: true,
  })
  expect(invoke).toHaveBeenLastCalledWith('chat_send', {
    request: { requestId, ticket, manual: true },
  })
  await cancel(requestId)
  expect(invoke).toHaveBeenLastCalledWith('chat_cancel', { request: { requestId } })
})
it.each([
  { ticket: '' },
  { requestId: 'other' },
  { model: 'other' },
  { destination: 'http://localhost:11434/api/chat' },
  { redacted: true },
  { prompt: 'changed' },
  { prompt: 'a\u202eb', redacted: true },
])('rejects mismatched approval %o', async (changed) => {
  vi.mocked(invoke).mockResolvedValueOnce({ ...preview, ...changed })
  await expect(prepare(requestId, model, raw)).rejects.toThrow('预览')
  expect(invoke).toHaveBeenCalledTimes(1)
})
it('refuses cross-provider previews and mismatched replies', async () => {
  vi.mocked(invoke)
    .mockResolvedValueOnce(preview)
    .mockResolvedValueOnce({
      ...preview,
      requestId: 'other',
      reply: raw,
      credentialSaveFailed: false,
    })
  await expect(prepare(requestId, api, raw)).rejects.toThrow('预览')
  await expect(send(preview)).rejects.toThrow('回复无效')
})
it('only displays a known local error for the matching request', async () => {
  vi.mocked(invoke)
    .mockRejectedValueOnce({ requestId, code: 'timeout', safeMessage: raw })
    .mockRejectedValueOnce({ requestId: 'other', code: 'timeout', safeMessage: raw })
  await expect(send(preview)).rejects.toThrow(/^模型请求超时，已停止等待。$/)
  await expect(send(preview)).rejects.toThrow(/^无法确认模型请求的结果。$/)
})
it('fails closed outside the desktop app', async () => {
  vi.mocked(isTauri).mockReturnValue(false)
  await expect(prepare(requestId, model, raw)).rejects.toThrow('桌面版')
  expect(invoke).not.toHaveBeenCalled()
})
