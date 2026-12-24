import { computed, ref, shallowRef } from 'vue'
import { fixtureConversations, fixtureModels } from './fixtures'
import type { Conversation, Model } from './models'

export function useAssistant(fixture: boolean) {
  const seeded = import.meta.env.MODE === 'fixture' && fixture
  const models = ref<Model[]>(seeded ? fixtureModels() : [])
  const conversations = ref<Conversation[]>(seeded ? fixtureConversations() : [])
  const modelId = shallowRef(models.value[0]?.id || '')
  const conversationId = shallowRef(conversations.value[0]?.id || '')
  const model = computed(() => models.value.find((item) => item.id === modelId.value))
  const conversation = computed(() =>
    conversations.value.find((item) => item.id === conversationId.value),
  )
  const options = computed(() =>
    conversations.value.map(({ id, title }) => ({ value: id, label: title })),
  )
  let sequence = 0
  function addConversation() {
    const id = 'ai-new-' + ++sequence
    conversations.value.unshift({
      id,
      title: '新会话 ' + sequence,
      source: model.value?.providerType === 'api' ? 'API' : '本地',
      text: '新对话已创建。描述当前终端里的问题，发送前请检查内容。',
    })
    conversationId.value = id
  }
  function removeConversation() {
    const list = conversations.value
    const index = list.findIndex((item) => item.id === conversationId.value)
    if (index < 0 || list.length < 2) return
    list.splice(index, 1)
    conversationId.value = list[Math.min(index, list.length - 1)]!.id
  }
  function saveModel(item: Model) {
    const index = models.value.findIndex((current) => current.id === item.id)
    if (index < 0) models.value.push(item)
    else models.value[index] = item
    if (!model.value) modelId.value = item.id
  }
  function removeModel(id: string) {
    models.value = models.value.filter((item) => item.id !== id)
    if (modelId.value === id) modelId.value = models.value[0]?.id || ''
  }
  return {
    model,
    modelId,
    models,
    saveModel,
    removeModel,
    conversation,
    conversationId,
    options,
    addConversation,
    removeConversation,
  }
}
