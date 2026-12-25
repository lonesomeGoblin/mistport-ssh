<script setup lang="ts">
import { nextTick, shallowRef, useTemplateRef, watch } from 'vue'
import type { Terminal } from '../../domain/types'
import { isSingleLineCommand } from '../assistant/commands'

const { active, visible } = defineProps<{ active: Terminal; visible: boolean }>()
const emit = defineEmits<{ execute: [id: string, bytes: Uint8Array]; notify: [message: string] }>()
interface Draft {
  terminal: string
  session: string
  text: string
}
const draft = shallowRef<Draft>()
const confirmation = shallowRef<Draft>()
const dialog = useTemplateRef('dialog')
const field = useTemplateRef('field')
function eligible(value: Draft) {
  return (
    visible &&
    !active.stopped &&
    active.sessionId === value.session &&
    active.id === value.terminal &&
    isSingleLineCommand(value.text)
  )
}
function clear() {
  dialog.value?.close()
  confirmation.value = undefined
  draft.value = undefined
}
watch([() => active.id, () => active.sessionId, () => active.stopped, () => visible], clear, {
  flush: 'sync',
})
async function stage(terminal: string, text: string, action: 'insert' | 'execute') {
  const value = { terminal, session: active.sessionId ?? '', text }
  if (!eligible(value)) return emit('notify', '终端已变化或命令不符合单行输入要求。')
  if (draft.value && draft.value.text !== text)
    return emit('notify', '请先处理终端中的待确认命令。')
  draft.value = value
  await nextTick()
  if (draft.value !== value || !eligible(value)) return
  if (action === 'insert') field.value?.focus()
  else review()
}
function review() {
  const value = draft.value
  if (!value || !eligible(value))
    return emit('notify', '请检查终端状态与命令，只能发送单行可打印文本。')
  confirmation.value = { ...value }
  dialog.value?.showModal()
}
function back() {
  confirmation.value = undefined
  dialog.value?.close()
}
function execute(event: MouseEvent) {
  const value = confirmation.value
  if (
    !event.isTrusted ||
    !dialog.value?.open ||
    !value ||
    !eligible(value) ||
    value.text !== draft.value?.text
  )
    return
  clear()
  emit('execute', value.terminal, new TextEncoder().encode(value.text + '\r'))
}
defineExpose({ stage })
</script>
<template>
  <section v-if="draft" class="staged-command" aria-label="终端待确认命令">
    <label for="terminalDraft">仅填入，未发送</label>
    <textarea
      ref="field"
      id="terminalDraft"
      v-model="draft.text"
      rows="2"
      spellcheck="false"
      autocomplete="off"
      maxlength="4096"
      aria-label="终端命令草稿"
    ></textarea>
    <button type="button" class="ghost-btn" @click="clear">清除</button>
    <button type="button" class="ghost-btn" @click="review">核对执行</button>
  </section>
  <Teleport to="body">
    <dialog ref="dialog" aria-labelledby="runTitle" @cancel.prevent="back">
      <h2 id="runTitle">确认向当前终端发送命令？</h2>
      <p>
        目标 <bdi>{{ active.host.user }}@{{ active.host.host }}:{{ active.host.port }}</bdi> ·
        <bdi>{{ active.label }}</bdi>
      </p>
      <p v-if="active.jumpSnapshot">
        经跳板
        <bdi
          >{{ active.jumpSnapshot.user }}@{{ active.jumpSnapshot.host }}:{{
            active.jumpSnapshot.port
          }}</bdi
        >
      </p>
      <pre dir="ltr">{{ confirmation?.text }}</pre>
      <p>
        确认后会发送完整命令和回车。终端可能已有输入，或正在运行其他程序。请先确认提示符和权限。模型建议可能修改文件、泄露数据或中断服务。
      </p>
      <footer>
        <button autofocus class="ghost-btn" type="button" @click="back">取消执行</button>
        <button class="ghost-btn confirm" type="button" @click="execute">确认发送并回车</button>
      </footer>
    </dialog>
  </Teleport>
</template>
<style scoped>
.staged-command {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 9px 12px;
  flex-wrap: wrap;
  border-top: 1px solid var(--hairline);
  color: var(--text-2);
  font-size: 12px;
}
textarea,
pre {
  font: 13px/1.6 var(--mono);
  background: rgba(0, 0, 0, 0.32);
  border: 1px solid var(--glass-border);
  border-radius: 8px;
  padding: 8px;
  color: var(--text);
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}
textarea {
  flex: 1;
  min-width: min(190px, 100%);
  resize: none;
}
dialog {
  margin: auto;
  padding: 20px;
  width: min(520px, 92vw);
  border-radius: 16px;
  background: #151c2b;
  border: 1px solid var(--glass-border);
  color: var(--text);
}
dialog::backdrop {
  background: rgb(0 0 0 / 50%);
}
h2 {
  font-size: 16px;
}
p {
  margin: 12px 0;
  font-size: 13px;
  line-height: 1.65;
  color: var(--text-2);
  overflow-wrap: anywhere;
}
pre {
  max-height: 40vh;
  overflow: auto;
}
footer {
  display: flex;
  justify-content: flex-end;
  gap: 10px;
}
.confirm {
  color: var(--amber);
}
</style>
