<script setup lang="ts">
import { useTemplateRef, watch } from 'vue'
import type { Exchange } from './useChat'
import { isSingleLineCommand } from './commands'

const props = defineProps<{
  messages: readonly Exchange[]
  error?: string
  stage?: 'preparing' | 'review' | 'sending'
  terminalId?: string
  host?: string
  connected: boolean
  configured: boolean
}>()
const emit = defineEmits<{
  manage: []
  stop: []
  copy: [command: string]
  command: [terminalId: string, command: string, action: 'insert' | 'execute']
}>()
const log = useTemplateRef<HTMLElement>('log')
watch(
  () => [props.messages, props.error, props.stage],
  () => {
    if (log.value) log.value.scrollTop = log.value.scrollHeight
  },
  { flush: 'post' },
)
function bound(message: Exchange) {
  return (
    props.connected &&
    !!message.terminalId &&
    message.terminalId === props.terminalId &&
    message.host === props.host
  )
}
function act(message: Exchange, line: string, action: 'copy' | 'insert' | 'execute') {
  if (!bound(message) || !props.messages.includes(message) || !isSingleLineCommand(line)) return
  if (action === 'copy') emit('copy', line)
  else emit('command', message.terminalId, line, action)
}
</script>
<template>
  <div class="ai-messages" ref="log" role="log" aria-label="当前会话消息">
    <div v-if="!messages.length" class="ai-content intro">
      <p v-if="!configured">添加本机 Ollama 模型或兼容 OpenAI 的 HTTPS 接口，即可开始对话。</p>
      <p v-else>输入问题后核对目的地和实际内容。每次只发送本条消息，历史对话仅保留在当前窗口。</p>
      <button v-if="!configured" class="mini-btn accent" @click="emit('manage')">配置模型</button>
    </div>
    <template v-for="message in messages" :key="message.id">
      <div class="msg user">
        <div class="bubble">{{ message.prompt }}</div>
      </div>
      <div class="msg ai">
        <div class="ai-content">
          <div class="ai-name">
            <bdi>{{ message.provider }} · {{ message.model }}</bdi>
          </div>
          <details class="source">
            <summary>请求来源与终端</summary>
            <bdi>{{ message.destination }}</bdi><br /><bdi>{{ message.host }}</bdi>
          </details>
          <p v-if="message.failure" class="failure" role="alert">{{ message.failure }}</p>
          <div v-if="message.reply" class="chat-reply">
            <template v-for="(part, i) in message.reply" :key="i">
              <p v-if="part.kind === 'text'" class="ai-message-text">{{ part.text }}</p>
              <div v-else class="code-block">
                <div class="code-top">
                  <span class="code-lang">{{ part.language }}</span>
                  <button
                    v-if="part.actionable"
                    class="code-copy"
                    :disabled="!bound(message)"
                    @click="act(message, part.text, 'copy')"
                  >
                    复制
                  </button>
                </div>
                <pre class="code-body">{{ part.text }}</pre>
                <div class="code-foot" v-if="part.actionable">
                  <button
                    class="mini-btn"
                    :disabled="!bound(message)"
                    @click="act(message, part.text, 'insert')"
                  >
                    插入终端
                  </button>
                  <button
                    class="mini-btn accent"
                    :disabled="!bound(message)"
                    @click="act(message, part.text, 'execute')"
                  >
                    执行
                  </button>
                </div>
                <p v-if="part.actionable" class="warning">
                  {{
                    bound(message)
                      ? '请核对模型给出的命令，执行前需再次确认。'
                      : '仅可在原终端使用此命令。'
                  }}
                </p>
              </div>
            </template>
          </div>
        </div>
      </div>
    </template>
    <div v-if="stage && stage !== 'review'" class="waiting">
      <span role="status">{{ stage === 'preparing' ? '正在生成本地预览…' : '正在等待回复…' }}</span>
      <button class="mini-btn" @click="emit('stop')">取消请求</button>
    </div>
    <p class="failure" role="alert" v-if="error">{{ error }}</p>
    <p class="failure" v-if="!connected">终端已断开，重新连接后可继续提问。</p>
  </div>
</template>
<style scoped>
.ai-messages {
  overflow-wrap: anywhere;
}
.ai-messages > * {
  flex: none;
}
.intro {
  padding: 8px 0;
}
.intro button {
  margin-top: 10px;
}
.source {
  font-size: 10.5px;
  color: var(--muted);
  margin-bottom: 6px;
}
.source summary {
  cursor: pointer;
}
.source bdi,
.ai-message-text,
.bubble,
.code-body {
  user-select: text;
  white-space: pre-wrap;
  unicode-bidi: plaintext;
}
.code-body {
  margin: 0;
}
.code-lang {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.waiting {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
  font-size: 11px;
  color: var(--text-2);
}
.ai-messages .failure,
.ai-content .warning {
  font-size: 11px;
  color: var(--amber);
}
.ai-content .warning {
  padding: 0 8px 8px;
}
.ai-messages button:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}
</style>
