<script setup lang="ts">
import { onMounted, shallowRef, useTemplateRef } from 'vue'
import type { Preview } from '../../gateways/chat'

const { preview, api } = defineProps<{ preview: Preview; api: boolean }>()
const emit = defineEmits<{ approve: [preview: Preview, manual: boolean]; cancel: [] }>()
const dialog = useTemplateRef<HTMLDialogElement>('dialog')
const manual = shallowRef(false)
function confirm(event: MouseEvent) {
  if (event.isTrusted && dialog.value?.open) emit('approve', preview, api && manual.value)
}
onMounted(() => dialog.value?.showModal())
</script>
<template>
  <Teleport to="body">
    <dialog
      ref="dialog"
      id="chatApproval"
      class="chat-approval"
      aria-labelledby="reviewMessage"
      @cancel.prevent="emit('cancel')"
    >
      <section class="approval-content">
        <h2 id="reviewMessage">核对本次发送</h2>
        <dl>
          <dt>目的地</dt>
          <dd id="chatDestination">
            <bdi>{{ preview.destination }}</bdi>
          </dd>
          <dt>模型</dt>
          <dd>
            <bdi>{{ preview.model }}</bdi>
          </dd>
        </dl>
        <p class="risk">
          {{
            api
              ? '内容将发送到所示 API，服务商可能记录请求并产生费用。授权后由 Windows 处理凭据。'
              : '内容将发送到本机 Ollama。请确认服务与模型可信，模型本身也可能访问外部服务。'
          }}
        </p>
        <strong>实际发送的消息</strong>
        <pre id="chatPrompt" tabindex="0">{{ preview.prompt }}</pre>
        <p>
          {{
            preview.redacted ? '已遮盖识别到的敏感信息。' : '未自动遮盖内容。'
          }}自动脱敏可能遗漏，请检查密钥、账号和私人数据。不会附带历史对话、文件或终端输出。
        </p>
        <label v-if="api" class="manual">
          <input v-model="manual" type="checkbox" />
          本次重新输入 API 密钥，跳过已保存的凭据
        </label>
        <footer>
          <button class="modal-btn" autofocus @click="emit('cancel')">取消</button>
          <button class="modal-btn primary" @click="confirm">授权并发送</button>
        </footer>
      </section>
    </dialog>
  </Teleport>
</template>
<style scoped>
.chat-approval {
  margin: auto;
  padding: 0;
  color: var(--text);
  border: 1px solid var(--glass-border);
  border-radius: 16px;
  width: min(520px, 92vw);
  max-height: 90vh;
  background: linear-gradient(145deg, #191f30, #101522);
}
.chat-approval::backdrop {
  background: rgba(0, 0, 0, 0.54);
}
.approval-content {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 12px;
  padding: 20px;
}
.approval-content h2 {
  font-size: 16px;
}
.approval-content dl {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr);
  gap: 6px 14px;
}
.approval-content dt,
.approval-content p {
  color: var(--text-2);
  font-size: 12px;
  line-height: 1.6;
}
.approval-content dd,
.approval-content pre {
  font: 12px/1.6 var(--font-mono);
  overflow-wrap: anywhere;
  white-space: break-spaces;
  user-select: text;
}
.approval-content pre {
  margin: 0;
  max-height: 32vh;
  overflow: auto;
  padding: 12px;
  background: rgba(0, 0, 0, 0.3);
  border: 1px solid var(--hairline);
  border-radius: 10px;
}
.approval-content .risk {
  color: var(--amber);
}
.manual {
  font-size: 13px;
  display: flex;
  align-items: center;
  gap: 8px;
}
.approval-content footer {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
}
</style>
