import { computed, onScopeDispose, shallowReactive, shallowRef, watch } from 'vue'
import { prepare, send, cancel, type Preview } from '../../gateways/chat'
import { splitReply, type ReplyPart } from './commands'
import type { Model } from './models'
import type { useAssistant } from './useAssistant'

interface Context {
  readonly visible: boolean
  readonly fixture: boolean
  readonly onlineTerminals: ReadonlySet<string>
  readonly terminalId?: string
  readonly terminalName: string
  readonly user: string
  readonly host?: string
}
interface Request {
  id: string
  conversation: string
  terminalId: string
  host: string
  model: Model
  stage: 'preparing' | 'review' | 'sending'
  preview?: Preview
}
export interface Exchange {
  id: string
  terminalId: string
  host: string
  destination: string
  model: string
  provider: string
  prompt: string
  reply?: ReplyPart[]
  failure?: string
}
interface Thread {
  messages: Exchange[]
  pending?: Request
  error?: string
}

const empty: Thread = { messages: [] }
const maxTurns = 32
const encoder = new TextEncoder()
function failure(reason: unknown) {
  return reason instanceof Error && reason.message ? reason.message : '请求失败，请检查模型与连接。'
}
export function useChat(
  state: ReturnType<typeof useAssistant>,
  context: Context,
  notify: (message: string) => void,
) {
  const threads = shallowReactive(new Map<string, Thread>())
  const draft = shallowRef('')
  const linked = shallowRef(false)
  const selected = computed(() => threads.get(state.conversationId.value) ?? empty)
  const preview = computed(() =>
    selected.value.pending?.stage === 'review' ? selected.value.pending.preview : undefined,
  )
  const connected = computed(
    () =>
      context.visible &&
      !!context.terminalId &&
      context.onlineTerminals.has(context.terminalId) &&
      !!context.host,
  )
  let disposed = false

  function current(request: Request) {
    return !disposed && threads.get(request.conversation)?.pending === request
  }
  async function revoke(requestId: string) {
    try {
      await cancel(requestId)
    } catch {
      if (!disposed) notify('无法确认后台取消结果，已停止接收回复。')
    }
  }
  function finish(request: Request, update: Pick<Exchange, 'reply' | 'failure'>) {
    const thread = threads.get(request.conversation)
    if (!thread || thread.pending !== request) return
    threads.set(request.conversation, {
      messages: thread.messages.map((item) =>
        item.id === request.id ? { ...item, ...update } : item,
      ),
    })
  }
  function stop(id = state.conversationId.value) {
    const thread = threads.get(id)
    const request = thread?.pending
    if (!request) return
    if (request.stage === 'sending')
      finish(request, { failure: '已停止等待。已经发送的内容无法撤回。' })
    else threads.set(id, { messages: thread.messages })
    void revoke(request.id)
  }
  function remove() {
    const id = state.conversationId.value
    if (state.options.value.length <= 1) return
    stop(id)
    threads.delete(id)
    state.removeConversation()
  }
  function valid(request: Request) {
    return (
      current(request) &&
      connected.value &&
      state.conversationId.value === request.conversation &&
      state.model.value === request.model &&
      context.terminalId === request.terminalId &&
      context.host === request.host
    )
  }
  async function start() {
    const model = state.model.value
    const conversation = state.conversationId.value
    if (
      disposed ||
      context.fixture ||
      !connected.value ||
      !context.host ||
      !context.terminalId ||
      !model ||
      !conversation ||
      selected.value.pending ||
      !draft.value.trim()
    )
      return
    const messages = selected.value.messages
    const prompt = linked.value
      ? draft.value + '\n\n终端名称：' + context.terminalName + '\n用户：' + context.user
      : draft.value
    if (encoder.encode(prompt).length > 16 * 1024) {
      threads.set(conversation, { messages, error: '含上下文的消息不能超过 16 KiB。' })
      return
    }
    if (messages.length >= maxTurns) {
      threads.set(conversation, { messages, error: '当前会话已达 32 轮，请新建会话。' })
      return
    }
    const request: Request = {
      id: crypto.randomUUID(),
      conversation,
      terminalId: context.terminalId,
      host: context.host,
      model,
      stage: 'preparing',
    }
    threads.set(conversation, { messages, pending: request })
    try {
      const prepared = await prepare(request.id, model, prompt)
      if (!valid(request)) {
        void revoke(request.id)
        return
      }
      if (
        prepared.requestId !== request.id ||
        prepared.model !== model.name ||
        !prepared.ticket ||
        !prepared.prompt ||
        !prepared.destination
      )
        throw new Error('预览与当前请求不一致，已阻止发送。')
      threads.set(conversation, {
        messages,
        pending: { ...request, stage: 'review', preview: prepared },
      })
    } catch (reason) {
      if (!current(request)) return
      threads.set(conversation, { messages, error: failure(reason) })
      void revoke(request.id)
    }
  }
  async function approve(displayed: Preview, manual = false) {
    const request = selected.value.pending
    if (!request || request.stage !== 'review' || request.preview !== displayed || !valid(request))
      return
    const pending: Request = { ...request, stage: 'sending' }
    const message: Exchange = {
      id: request.id,
      terminalId: request.terminalId,
      host: request.host,
      model: displayed.model,
      destination: displayed.destination,
      provider: request.model.provider,
      prompt: displayed.prompt,
    }
    threads.set(request.conversation, { messages: [...selected.value.messages, message], pending })
    draft.value = ''
    linked.value = false
    try {
      const { reply: answer, credentialSaveFailed } = await send(displayed, manual)
      if (!current(pending)) return
      if (!answer.trim()) throw new Error('模型没有返回内容。')
      finish(pending, { reply: splitReply(answer) })
      if (credentialSaveFailed)
        notify('已收到回复，但密钥未保存，旧值可能仍有效。下次请勾选重新输入。')
    } catch (reason) {
      if (current(pending)) finish(pending, { failure: failure(reason) })
    }
  }

  function stopAll() {
    for (const id of threads.keys()) stop(id)
  }
  function invalidateReview() {
    for (const [id, thread] of threads)
      if (thread.pending && thread.pending.stage !== 'sending') stop(id)
  }
  watch(
    [
      state.conversationId,
      state.model,
      () => context.terminalId,
      () => context.host,
      () => context.terminalName,
      () => context.user,
    ],
    ([id], [before]) => {
      invalidateReview()
      if (!context.fixture) linked.value = false
      if (id !== before) draft.value = ''
    },
  )
  watch(
    () => state.models.value.slice(),
    (models) => {
      for (const [id, thread] of threads)
        if (thread.pending && !models.includes(thread.pending.model)) stop(id)
    },
  )
  watch([() => context.visible, () => context.onlineTerminals], ([visible, online]) => {
    if (context.fixture) return
    if (!connected.value) linked.value = false
    for (const [id, thread] of threads) {
      const pending = thread.pending
      if (pending && (!visible || !online.has(pending.terminalId))) stop(id)
    }
  })
  onScopeDispose(() => {
    disposed = true
    stopAll()
    threads.clear()
  })
  return { draft, linked, selected, preview, connected, start, approve, stop, remove }
}
