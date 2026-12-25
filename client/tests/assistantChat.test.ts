import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { effectScope, nextTick, shallowReactive } from 'vue'
import { prepare, send, cancel, type Preview } from '../src/gateways/chat'
import { useAssistant } from '../src/features/assistant/useAssistant'
import { useChat } from '../src/features/assistant/useChat'
import { isSingleLineCommand, splitReply } from '../src/features/assistant/commands'
import { createModel, validateModel, type ModelForm } from '../src/features/assistant/models'

vi.mock('../src/gateways/chat', () => ({ prepare: vi.fn(), send: vi.fn(), cancel: vi.fn() }))
it.each(['name', 'provider', 'endpoint', 'context', 'tags'])(
  'blocks credential-like model metadata in %s',
  (field) => {
    const sample = ['sk', 'fictional'].join('-')
    const value = field === 'endpoint' ? 'https://api.example.com/' + sample : sample
    expect(validateModel({ ...api, [field]: value }, [])).toContain('凭据')
  },
)

const local: ModelForm = {
  providerType: 'local',
  name: 'test-chat:1',
  provider: '',
  endpoint: '',
  context: '',
  tags: '',
}
const api: ModelForm = {
  ...local,
  providerType: 'api',
  provider: 'Test',
  endpoint: 'https://example.org/v1',
  name: 'remote',
}
const destination = 'http://127.0.0.1:11434/api/chat'
const scopes = new Set<ReturnType<typeof effectScope>>()
function create() {
  const scope = effectScope()
  scopes.add(scope)
  const context = shallowReactive({
    fixture: false,
    visible: true,
    terminalId: 'first',
    host: 'alex@example.org:22',
    terminalName: 'demo-node',
    user: 'alex',
    onlineTerminals: new Set(['first', 'second']),
  })
  const state = useAssistant(false)
  state.saveModel(createModel(local, 'local'))
  state.saveModel(createModel(api, 'api'))
  state.addConversation()
  const notify = vi.fn()
  const chat = scope.run(() => useChat(state, context, notify))
  if (!chat) throw new Error('无作用域')
  return { context, state, notify, chat, close: () => scope.stop() }
}
function pending<T>() {
  let resolve!: (value: T) => void
  const result = new Promise<T>((finish) => {
    resolve = finish
  })
  return { resolve, result }
}
beforeEach(() => {
  vi.resetAllMocks()
  vi.mocked(prepare).mockImplementation(async (requestId, model, prompt) =>
    Object.freeze({
      requestId,
      ticket: crypto.randomUUID(),
      destination:
        model.providerType === 'local' ? destination : model.endpoint + '/chat/completions',
      model: model.name,
      prompt: prompt.replaceAll('示例内容', '[已脱敏]'),
      redacted: prompt.includes('示例内容'),
    }),
  )
  vi.mocked(send).mockResolvedValue({
    reply: '说明\n```bash\nuptime\n```',
    credentialSaveFailed: false,
  })
  vi.mocked(cancel).mockResolvedValue(undefined)
})
afterEach(() => {
  for (const scope of scopes) scope.stop()
  scopes.clear()
})

it('预览模式收起恢复后保留关联状态且永不调用模型', async () => {
  const { context, chat } = create()
  context.fixture = true
  chat.linked.value = true
  chat.draft.value = '模拟'
  context.visible = false
  await nextTick()
  context.visible = true
  await nextTick()
  await chat.start()
  expect(chat.linked.value).toBe(true)
  expect(prepare).not.toHaveBeenCalled()
  expect(send).not.toHaveBeenCalled()
})
it('达到当前会话内存上限时不再请求，新会话仍可核对预览', async () => {
  const { state, chat } = create()
  for (let i = 0; i < 32; i++) {
    chat.draft.value = '问题'
    await chat.start()
    const review = chat.preview.value
    if (!review) throw new Error('缺少预览')
    await chat.approve(review)
  }
  chat.draft.value = '下一轮'
  await chat.start()
  expect(prepare).toHaveBeenCalledTimes(32)
  expect(chat.selected.value.error).toContain('32 轮')
  state.addConversation()
  await nextTick()
  chat.draft.value = '新问题'
  await chat.start()
  expect(chat.preview.value?.prompt).toBe('新问题')
  expect(send).toHaveBeenCalledTimes(32)
})
it('切模型和关联上下文不发请求，每次只提交核对过的一张预览', async () => {
  const { state, chat } = create()
  expect(chat.linked.value).toBe(false)
  state.modelId.value = 'api'
  await nextTick()
  expect(prepare).not.toHaveBeenCalled()
  expect(send).not.toHaveBeenCalled()
  chat.draft.value = '示例内容'
  await chat.start()
  const approved = chat.preview.value
  if (!approved) throw new Error('缺少预览')
  expect(approved.prompt).toBe('[已脱敏]')
  expect(approved.destination).toBe('https://example.org/v1/chat/completions')
  expect(prepare).toHaveBeenCalledWith(approved.requestId, state.model.value, '示例内容')
  expect(send).not.toHaveBeenCalled()
  await chat.approve({ ...approved, prompt: 'other' })
  expect(send).not.toHaveBeenCalled()
  await chat.approve(approved)
  await chat.approve(approved)
  expect(send).toHaveBeenCalledTimes(1)
  expect(send).toHaveBeenCalledWith(approved, false)
  expect(chat.selected.value.messages[0]).toMatchObject({
    prompt: '[已脱敏]',
    model: 'remote',
    provider: 'Test',
    terminalId: 'first',
    destination: approved.destination,
  })
  chat.draft.value = '继续'
  chat.linked.value = true
  await chat.start()
  expect(chat.preview.value?.prompt).toBe('继续\n\n终端名称：demo-node\n用户：alex')
  chat.stop()
  expect(cancel).toHaveBeenCalled()
  expect(chat.draft.value).toBe('继续')
  expect(send).toHaveBeenCalledTimes(1)
})
it('当前终端、模型、会话改变使待批准预览失效，拒绝迟到回复', async () => {
  const { state, context, chat } = create()
  chat.draft.value = '测试'
  chat.linked.value = true
  await chat.start()
  const preview = chat.preview.value
  if (!preview) throw new Error('缺少预览')
  context.terminalId = 'new'
  await chat.approve(preview)
  await nextTick()
  expect(send).not.toHaveBeenCalled()
  expect(chat.linked.value).toBe(false)
  expect(chat.preview.value).toBeUndefined()
  const late = pending<Preview>()
  vi.mocked(prepare).mockReturnValueOnce(late.result)
  const preparation = chat.start()
  state.modelId.value = 'api'
  await nextTick()
  late.resolve(preview)
  await preparation
  expect(chat.preview.value).toBeUndefined()
  await chat.start()
  state.addConversation()
  await nextTick()
  expect(chat.draft.value).toBe('')
  expect(send).not.toHaveBeenCalled()
  expect(cancel).toHaveBeenCalled()
})
it('已授权的回复回到原会话并保留原模型和目标，不随当前选择改绑', async () => {
  const { state, chat } = create()
  const original = state.conversationId.value
  const response = pending<Awaited<ReturnType<typeof send>>>()
  vi.mocked(send).mockReturnValueOnce(response.result)
  chat.draft.value = '问题'
  await chat.start()
  const preview = chat.preview.value
  if (!preview) throw new Error('缺少预览')
  const sending = chat.approve(preview)
  state.addConversation()
  state.modelId.value = 'api'
  await nextTick()
  response.resolve({ reply: '回复\n```sh\npwd\n```', credentialSaveFailed: false })
  await sending
  expect(chat.selected.value.messages).toHaveLength(0)
  state.conversationId.value = original
  expect(chat.selected.value.messages[0]).toMatchObject({
    model: local.name,
    terminalId: 'first',
    host: 'alex@example.org:22',
    provider: 'Ollama',
    reply: [
      { kind: 'text', text: '回复' },
      { kind: 'code', language: 'sh', text: 'pwd', actionable: true },
    ],
  })
  expect(cancel).not.toHaveBeenCalled()
})
it('只取消已断开的原终端请求，切换到已断开标签不影响其他终端', async () => {
  const { chat, context } = create()
  const reply = pending<Awaited<ReturnType<typeof send>>>()
  vi.mocked(send).mockReturnValueOnce(reply.result)
  chat.draft.value = '请求'
  await chat.start()
  const preview = chat.preview.value
  if (!preview) throw new Error('缺少预览')
  const sending = chat.approve(preview)
  context.terminalId = 'second'
  context.onlineTerminals = new Set(['first'])
  await nextTick()
  expect(cancel).not.toHaveBeenCalled()
  context.onlineTerminals = new Set(['second'])
  await nextTick()
  expect(cancel).toHaveBeenCalledWith(preview.requestId)
  reply.resolve({ reply: '迟到', credentialSaveFailed: false })
  await sending
  expect(chat.selected.value.messages[0]?.reply).toBeUndefined()
})
it.each(['停止', '删除', '离开', '断开', '移除模型', '销毁'])(
  '%s 后清理请求，不显示迟到内容',
  async (mode) => {
    const { state, context, chat, close } = create()
    state.addConversation()
    await nextTick()
    const response = pending<Awaited<ReturnType<typeof send>>>()
    vi.mocked(send).mockReturnValueOnce(response.result)
    chat.draft.value = '问题'
    await chat.start()
    const preview = chat.preview.value
    if (!preview) throw new Error('缺少预览')
    const sending = chat.approve(preview)
    if (mode === '停止') chat.stop()
    if (mode === '删除') chat.remove()
    if (mode === '离开') context.visible = false
    if (mode === '断开') context.onlineTerminals = new Set()
    if (mode === '移除模型') state.removeModel('local')
    if (mode === '销毁') close()
    await nextTick()
    expect(cancel).toHaveBeenCalledWith(preview.requestId)
    response.resolve({ reply: '迟到', credentialSaveFailed: false })
    await sending
    expect(chat.selected.value.messages.some((item) => item.reply)).toBe(false)
    expect(send).toHaveBeenCalledTimes(1)
  },
)
it('限制包含上下文的总字节，保留失败状态，超时不重试', async () => {
  const { chat } = create()
  chat.draft.value = 'x'.repeat(16384)
  chat.linked.value = true
  await chat.start()
  expect(chat.selected.value.error).toContain('16 KiB')
  expect(prepare).not.toHaveBeenCalled()
  chat.draft.value = '重试'
  vi.mocked(prepare).mockRejectedValueOnce(new Error('内容敏感'))
  await chat.start()
  expect(chat.selected.value.error).toBe('内容敏感')
  expect(chat.draft.value).toBe('重试')
  await chat.start()
  const preview = chat.preview.value
  if (!preview) throw new Error('缺少预览')
  vi.mocked(send).mockRejectedValueOnce(new Error('超时'))
  await chat.approve(preview)
  expect(chat.selected.value.messages[0].failure).toBe('超时')
  expect(send).toHaveBeenCalledTimes(1)
})

it('仅完整围栏中的单行 shell 代码可操作，不执行回复中的工具指令', () => {
  const parts = splitReply(
    '调用工具 <img> \r\n```bash\r\npwd\r\n```\r\n```json\n{"tool":"run"}\n```\n```\na\nb\n```\n```sh\n未闭合',
  )
  expect(parts.filter((item) => item.kind === 'code' && item.actionable)).toEqual([
    { kind: 'code', language: 'bash', text: 'pwd', actionable: true },
  ])
  expect(parts.at(-1)).toMatchObject({ kind: 'text', text: '```sh\n未闭合' })
  expect(isSingleLineCommand('echo "中文"')).toBe(true)
  expect(isSingleLineCommand('a'.repeat(4096))).toBe(true)
  for (const bad of [
    '',
    '   ',
    'x\n',
    'x\r',
    'x\t',
    '\u001b[A',
    '\u0085',
    '\u200b',
    'a\u2800b',
    'a\u034fb',
    'a\u00a0b',
    '\u202e',
    'x\u2028y',
    'x\u2029y',
    '中'.repeat(1400),
    'a'.repeat(4097),
  ])
    expect(isSingleLineCommand(bad)).toBe(false)
})
it('排除含凭据、重写和控制字符的接口地址及歧义模型标识', () => {
  for (const endpoint of [
    'https://example.org?',
    'https://example.org#',
    'https://@example.org',
    'https://exa\tmple.org',
    'https://example.org\\other',
    'https://example.org/a/../b',
    'https://example.org/%2e',
    'https:///example.org',
  ])
    expect(validateModel({ ...api, endpoint }, [])).toBeTruthy()
  for (const name of ['name name', 'a'.repeat(129), 'model/..', 'name\u202e'])
    expect(validateModel({ ...local, name }, [])).toBeTruthy()
})
