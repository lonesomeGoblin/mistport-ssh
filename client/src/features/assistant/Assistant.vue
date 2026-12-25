<script setup lang="ts">
import { computed, onMounted, onUnmounted, shallowRef, useTemplateRef, watch } from 'vue'
import MpSelect from '../../ui/MpSelect.vue'
import ChatApproval from './ChatApproval.vue'
import ChatMessages from './ChatMessages.vue'
import { useChat } from './useChat'
import ModelManager from './ModelManager.vue'
import ModelPill from './ModelPill.vue'
import { useAssistant } from './useAssistant'
import type { Model } from './models'

const props = defineProps<{
  terminalName: string
  user: string
  visible: boolean
  fixture: boolean
  terminalId?: string
  onlineTerminals: ReadonlySet<string>
  host?: string
}>()
const emit = defineEmits<{
  notify: [message: string]
  command: [terminalId: string, command: string, action: 'insert' | 'execute']
}>()
const demo = import.meta.env.MODE === 'fixture' && props.fixture
const state = useAssistant(props.fixture)
if (!demo) state.addConversation()
const {
  draft,
  linked: context,
  selected,
  preview,
  connected,
  start,
  approve,
  stop,
  remove,
} = useChat(state, props, (message) => emit('notify', message))
const {
  model,
  modelId,
  models,
  saveModel,
  removeModel,
  conversation,
  conversationId,
  options,
  addConversation,
} = state
const panel = useTemplateRef<HTMLElement>('panel')
const composer = useTemplateRef<HTMLTextAreaElement>('composer')
const compact = shallowRef(false)
const managing = shallowRef(false)
if (demo) context.value = true
const locked = computed(
  () => !!selected.value.pending && selected.value.pending.stage !== 'sending',
)
const source = computed(() => (model.value?.providerType === 'api' ? 'API' : '本地'))
const parts = computed(() => conversation.value?.text.split('`') ?? [])
const observer = new ResizeObserver(() => {
  compact.value = (panel.value?.getBoundingClientRect().width ?? 0) < 276
})
onMounted(() => {
  if (panel.value) observer.observe(panel.value)
})
onUnmounted(() => observer.disconnect())
watch(
  () => [props.terminalName, props.user],
  () => {
    if (demo) context.value = true
  },
)
watch(
  () => props.visible,
  (visible) => {
    if (!visible) managing.value = false
  },
)
function useModel(item: Model) {
  modelId.value = item.id
  emit('notify', '已切换模型：' + item.name)
}
function prompt(text: string) {
  if (locked.value) return
  draft.value = text
  composer.value?.focus()
}
async function copy(command: string) {
  try {
    await navigator.clipboard.writeText(command)
    emit('notify', '已复制命令')
  } catch {
    emit('notify', '无法访问剪贴板')
  }
}
function unavailable(action: string) {
  if (demo) emit('notify', '模拟环境，未' + action)
}
</script>

<template>
  <aside
    class="ai-panel glass-panel"
    id="aiPanel"
    ref="panel"
    aria-label="AI 助手"
    :inert="!visible"
    :aria-hidden="!visible"
  >
    <div class="ai-head" :class="{ 'ai-head-compact': compact }">
      <div class="ai-title">
        <span class="ai-avatar"
          ><svg
            class="ic"
            width="15"
            height="15"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.6"
            stroke-linecap="round"
            stroke-linejoin="round"
          >
            <path
              d="M9.937 15.5A2 2 0 0 0 8.5 14.063l-6.135-1.582a.5.5 0 0 1 0-.962L8.5 9.936A2 2 0 0 0 9.937 8.5l1.582-6.135a.5.5 0 0 1 .963 0L14.063 8.5A2 2 0 0 0 15.5 9.937l6.135 1.581a.5.5 0 0 1 0 .964L15.5 14.063a2 2 0 0 0-1.437 1.437l-1.582 6.135a.5.5 0 0 1-.963 0z"
            />
            <path d="M20 3v4M22 5h-4M4 17v2M5 18H3" /></svg
        ></span>
        AI 助手
      </div>
      <span
        v-if="model"
        class="badge-local"
        :class="{ api: model.providerType === 'api' }"
        id="aiProviderBadge"
      >
        <span class="dot"></span
        ><span class="provider-badge-text" id="aiProviderBadgeText"
          >{{ source }} · {{ model.provider }}</span
        >
      </span>
      <div class="ai-head-actions">
        <button
          class="icon-btn"
          id="openModelManager"
          aria-label="模型管理"
          data-tooltip="模型管理"
          @click="managing = true"
        >
          <svg
            class="ic"
            width="14"
            height="14"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.7"
            stroke-linecap="round"
            stroke-linejoin="round"
          >
            <path d="M4 7h8M16 7h4M4 17h4M12 17h8" />
            <circle cx="14" cy="7" r="2" />
            <circle cx="10" cy="17" r="2" />
          </svg>
        </button>
      </div>
    </div>
    <div class="ai-current-session">
      <span class="ai-current-session-label">当前会话</span>
      <MpSelect
        v-if="visible"
        v-model="conversationId"
        :options="options"
        label="切换 AI 会话"
        id="aiSessionSelect"
        :min-width="232"
      />
      <button
        class="conn-icon-btn"
        id="newAiConversation"
        aria-label="新增会话"
        data-tooltip="新增会话"
        @click="addConversation"
      >
        <svg
          class="ic"
          width="15"
          height="15"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="1.8"
          stroke-linecap="round"
          aria-hidden="true"
        >
          <path d="M5 12h14M12 5v14" />
        </svg>
      </button>
      <button
        class="conn-icon-btn danger"
        id="deleteAiConversation"
        aria-label="删除会话"
        :disabled="options.length <= 1"
        :data-tooltip="options.length <= 1 ? '至少保留一个会话' : '删除会话'"
        @click="remove"
      >
        <svg
          class="ic"
          width="13"
          height="13"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="1.8"
          stroke-linecap="round"
          stroke-linejoin="round"
        >
          <path d="M4 7h16M9 7V4.5h6V7M6.5 7l1 12.5h9L17.5 7M10 11v5M14 11v5" />
        </svg>
      </button>
    </div>
    <div class="ai-context">
      <span class="ctx-label">上下文</span>
      <span class="ctx-chip"
        ><span v-if="context" class="dot"></span
        >{{ context ? terminalName + ' · ' + user : '未关联' }}</span
      >
      <button
        class="ctx-clear"
        :class="{ danger: context }"
        :disabled="!demo && (!connected || locked)"
        :data-tooltip="
          demo
            ? undefined
            : context
              ? '本次包含终端名和用户'
              : '仅附加终端名称和用户，不读取终端输出'
        "
        :aria-label="context ? '清除上下文' : '关联当前终端'"
        @click="context = !context"
      >
        <svg
          v-if="context"
          class="ic"
          width="11"
          height="11"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="1.8"
          stroke-linecap="round"
        >
          <path d="M6 6l12 12M18 6 6 18" /></svg
        ><svg
          v-else
          class="ic"
          width="15"
          height="15"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="1.8"
          stroke-linecap="round"
          aria-hidden="true"
        >
          <path d="M5 12h14M12 5v14" />
        </svg>
      </button>
    </div>
    <ChatMessages
      v-if="!demo"
      :key="conversationId"
      :messages="selected.messages"
      :error="selected.error"
      :stage="selected.pending?.stage"
      :terminal-id
      :host
      :connected
      :configured="!!model"
      @stop="stop()"
      @copy="copy"
      @manage="managing = true"
      @command="(id, line, action) => emit('command', id, line, action)"
    />
    <div v-else class="ai-messages" :key="'demo-' + conversationId">
      <template v-if="conversation">
        <div v-if="conversation.question" class="msg user">
          <div class="bubble">{{ conversation.question }}</div>
          <div class="msg-time">{{ conversation.time }}</div>
        </div>
        <div class="msg ai">
          <span class="ai-avatar sm"
            ><svg
              class="ic"
              width="12"
              height="12"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="1.7"
              stroke-linecap="round"
              stroke-linejoin="round"
            >
              <path
                d="M9.937 15.5A2 2 0 0 0 8.5 14.063l-6.135-1.582a.5.5 0 0 1 0-.962L8.5 9.936A2 2 0 0 0 9.937 8.5l1.582-6.135a.5.5 0 0 1 .963 0L14.063 8.5A2 2 0 0 0 15.5 9.937l6.135 1.581a.5.5 0 0 1 0 .964L15.5 14.063a2 2 0 0 0-1.437 1.437l-1.582 6.135a.5.5 0 0 1-.963 0z"
              />
              <path d="M20 3v4M22 5h-4M4 17v2M5 18H3" /></svg
          ></span>
          <div class="ai-content">
            <div class="ai-name">
              Mistport AI <span class="ml">{{ conversation.source }}</span>
            </div>
            <p class="ai-message-text">
              <template v-for="(part, index) in parts" :key="index"
                ><code v-if="index % 2" class="ai-inline-code">{{ part }}</code
                ><template v-else>{{ part }}</template></template
              >
            </p>
            <div v-if="conversation.command" class="code-block">
              <div class="code-top">
                <span class="code-lang">bash</span
                ><button class="code-copy" @click="copy(conversation.command)">复制</button>
              </div>
              <div class="code-body">{{ conversation.command }}</div>
              <div class="code-foot">
                <button class="mini-btn" @click="unavailable('插入命令')">插入终端</button>
                <button class="mini-btn accent" @click="unavailable('执行命令')">
                  <svg
                    class="ic"
                    width="10"
                    height="10"
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="2"
                    stroke-linejoin="round"
                  >
                    <path d="m8 5 11 7-11 7Z" />
                  </svg>
                  执行
                </button>
              </div>
            </div>
            <p v-if="conversation.after" class="ai-message-text">{{ conversation.after }}</p>
            <div v-if="conversation.note" class="ai-note">
              <svg
                class="ic"
                width="12"
                height="12"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="1.7"
                stroke-linecap="round"
                stroke-linejoin="round"
              >
                <path d="M12 3 5 6v5.5c0 4.2 2.8 7.8 7 9 4.2-1.2 7-4.8 7-9V6Z" />
              </svg>
              {{ conversation.note }}
            </div>
          </div>
        </div>
      </template>
      <p v-else>尚未配置 AI 服务。</p>
    </div>
    <div class="quick-prompts">
      <button
        v-for="text in ['解释报错', '优化命令', '分析日志']"
        :key="text"
        class="chip"
        @click="prompt(text)"
      >
        {{ text }}
      </button>
    </div>
    <div class="ai-composer">
      <textarea
        class="ai-composer-input"
        ref="composer"
        v-model="draft"
        :style="preview ? { visibility: 'hidden' } : undefined"
        :placeholder="demo ? '描述问题，或输入 / 调用命令…' : '输入问题，发送前可核对内容…'"
        :readonly="locked"
        spellcheck="false"
        autocomplete="off"
        autocapitalize="off"
        aria-label="给 AI 助手发消息"
      ></textarea>
      <div class="composer-foot">
        <ModelPill
          :model="model"
          :models="models"
          :visible="visible"
          @select="useModel"
          @manage="managing = true"
        />
        <button
          class="send-btn"
          aria-label="发送"
          :disabled="!demo && (!connected || !model || !draft.trim() || !!selected.pending)"
          :data-tooltip="demo ? undefined : '预览并核对本次发送'"
          @click="demo ? unavailable('发送消息') : start()"
        >
          <svg
            class="ic"
            width="15"
            height="15"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="2"
            stroke-linecap="round"
            stroke-linejoin="round"
          >
            <path d="M12 19V5M6 11l6-6 6 6" />
          </svg>
        </button>
      </div>
    </div>
    <ChatApproval
      v-if="visible && preview"
      :key="preview.requestId"
      :preview
      :api="model?.providerType === 'api'"
      @cancel="stop()"
      @approve="approve"
    />
    <ModelManager
      v-if="managing"
      :active="modelId"
      :models="models"
      @close="managing = false"
      @select="useModel"
      @save="saveModel"
      @remove="removeModel"
    />
  </aside>
</template>
<style scoped>
.send-btn:disabled,
.ctx-clear:disabled {
  opacity: 0.48;
  cursor: not-allowed;
}
</style>
