import { describe, expect, it } from 'vitest'
import { createModel, validateModel, type ModelForm } from '../src/features/assistant/models'
import { useAssistant } from '../src/features/assistant/useAssistant'

const local: ModelForm = {
  name: ' test-model ',
  providerType: 'local',
  tags: 'a，b、a',
  provider: 'discarded',
  endpoint: 'discarded',
  context: ' ',
}
describe('model management', () => {
  it('normalizes the name and tags and discards irrelevant provider fields', () => {
    const model = createModel(local, 'model-1')
    expect(model).toMatchObject({
      name: 'test-model',
      tags: ['a', 'b'],
      provider: 'Ollama',
      endpoint: '本机 11434',
      context: '32K',
      status: '未检测',
    })
    expect(validateModel({ ...local, name: ' ' }, [])).toBeTruthy()
    expect(validateModel({ ...local, name: ' TEST-model ' }, [model])).toBeTruthy()
    expect(validateModel(local, [model], model.id)).toBe('')
  })
  it.each([
    '',
    'not-an-address',
    'http://example.org',
    'https://user@example.org',
    'https://example.org?param=1',
    'https://example.org#fragment',
  ])('rejects invalid API destination %s', (endpoint) => {
    expect(validateModel({ ...local, providerType: 'api', endpoint }, [])).toBeTruthy()
  })
  it('adding an API destination preserves current model and conversation and sends nothing', () => {
    const state = useAssistant(false)
    expect(state.models.value).toHaveLength(0)
    expect(state.options.value).toHaveLength(0)
    state.saveModel(createModel(local, 'model-1'))
    state.addConversation()
    const first = state.conversationId.value
    const api: ModelForm = {
      ...local,
      providerType: 'api',
      name: 'api-model',
      provider: 'Provider',
      endpoint: 'https://example.org/v1',
    }
    expect(validateModel(api, state.models.value)).toBe('')
    state.saveModel(createModel(api, 'model-2'))
    expect(state.modelId.value).toBe('model-1')
    state.modelId.value = 'model-2'
    expect(state.conversationId.value).toBe(first)
    expect(state.conversation.value?.source).toBe('本地')
    state.addConversation()
    expect(state.conversation.value?.source).toBe('API')
    expect(state.options.value[0]?.value).toBe(state.conversationId.value)
    state.removeConversation()
    expect(state.conversationId.value).toBe(first)
    state.removeConversation()
    expect(state.options.value).toHaveLength(1)
    expect(state.modelId.value).toBe('model-2')
    state.removeModel('model-2')
    expect(state.modelId.value).toBe('model-1')
    state.removeModel('model-1')
    expect(state.model.value).toBeUndefined()
  })
})
