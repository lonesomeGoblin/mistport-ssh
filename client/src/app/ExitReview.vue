<script setup lang="ts">
import { onMounted, onUnmounted, shallowRef, useTemplateRef } from 'vue'
import { Channel, invoke, isTauri } from '@tauri-apps/api/core'
import { hasPendingChange } from '../gateways/sftp'
const props = defineProps<{ dirty: boolean; pending: number }>()
const emit = defineEmits<{ notify: [message: string] }>()
const dialog = useTemplateRef('dialog')
const transferWarning = shallowRef(false)
const changeWarning = shallowRef(false)
let answering = false
async function answer(close: boolean, discard = false) {
  if (answering) return
  answering = true
  dialog.value?.close()
  try {
    await invoke('answer_exit', { close, discard })
  } catch {
    emit('notify', '未能关闭窗口，请先检查文件与传输队列。')
  } finally {
    answering = false
  }
}
function refresh(event: KeyboardEvent) {
  if (event.key === 'F5' || ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'r'))
    event.preventDefault()
}
function unload(event: BeforeUnloadEvent) {
  if (!answering && (props.dirty || props.pending || hasPendingChange())) event.preventDefault()
}
onMounted(async () => {
  if (!isTauri()) return
  window.addEventListener('keydown', refresh, true)
  window.addEventListener('beforeunload', unload)
  const events = new Channel<boolean>()
  events.onmessage = (pending) => {
    if (answering) return
    transferWarning.value = pending || props.pending > 0
    changeWarning.value = hasPendingChange()
    if (!props.dirty && !transferWarning.value && !changeWarning.value) return void answer(true)
    if (!dialog.value?.open) dialog.value?.showModal()
  }
  try {
    await invoke('watch_exit', { events })
  } catch {
    emit('notify', '退出保护不可用，关闭前请检查草稿和传输任务。')
  }
})
onUnmounted(() => {
  window.removeEventListener('keydown', refresh, true)
  window.removeEventListener('beforeunload', unload)
})
</script>
<template>
  <dialog ref="dialog" aria-labelledby="exitTitle" @cancel.prevent="answer(false)">
    <h2 id="exitTitle">退出雾港 SSH？</h2>
    <p v-if="dirty">未保存的草稿只保存在内存中，退出后无法恢复。</p>
    <p v-if="changeWarning">远端文件操作尚未确认。请等待写入和回读结束再退出。</p>
    <p v-if="transferWarning">
      退出将中止未完成的传输，重启后无法续传，远端可能遗留临时文件。建议返回工作台，在传输队列中完成或取消任务。
    </p>
    <footer>
      <button type="button" autofocus class="ghost-btn" @click="answer(false)">返回处理</button>
      <button type="button" class="ghost-btn danger" @click="answer(true, true)">放弃并退出</button>
    </footer>
  </dialog>
</template>
<style scoped>
dialog {
  margin: auto;
  color: var(--text);
  background: #151c2b;
  border: 1px solid var(--glass-border);
  border-radius: 16px;
  padding: 20px;
  width: min(410px, 92vw);
}
dialog::backdrop {
  background: rgb(0 0 0 / 48%);
}
h2 {
  font-size: 16px;
}
p {
  color: var(--text-2);
  margin: 14px 0;
  line-height: 1.65;
}
footer {
  display: flex;
  gap: 10px;
  justify-content: flex-end;
}
.danger {
  color: var(--rose);
}
</style>
