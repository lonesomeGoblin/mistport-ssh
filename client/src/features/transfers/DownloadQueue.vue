<script setup lang="ts">
import { computed, watch, shallowRef, useTemplateRef } from 'vue'
import type { LiveTransfer } from './liveQueue'
import type { Transfer } from './queue'
const {
  tasks,
  open,
  pending,
  host,
  directory = 'Downloads',
} = defineProps<{
  live?: boolean
  tasks: (Transfer | LiveTransfer)[]
  open: boolean
  pending: number
  host: string
  directory?: string
}>()
const emit = defineEmits<{
  close: []
  toggle: [id: number]
  remove: [id: number]
  abandon: [id: number]
  clear: []
}>()
const selected = shallowRef<LiveTransfer>()
const confirm = useTemplateRef('confirm')
function review(task: LiveTransfer) {
  selected.value = task
  confirm.value?.showModal()
}
function canCancel(task: Transfer | LiveTransfer) {
  return 'direction' in task && !['done', 'cancelled', 'failed'].includes(task.status)
}
const labels = {
  failed: '失败',
  cancelled: '已取消',
  downloading: '下载中',
  queued: '等待中',
  paused: '已暂停',
  done: '已完成',
}
const source = computed(() => {
  const hosts = new Set(tasks.map((task) => task.host))
  return hosts.size > 1 ? '多个主机' : (tasks[0]?.host ?? host)
})
function outside(event: PointerEvent) {
  if (
    !confirm.value?.open &&
    event.target instanceof Element &&
    !event.target.closest('#queuePanel,#openQueue')
  )
    emit('close')
}
function close() {
  emit('close')
  document.getElementById('openQueue')?.focus({ preventScroll: true })
}
function escape(event: KeyboardEvent) {
  if (!confirm.value?.open && event.key === 'Escape' && !event.defaultPrevented) {
    event.preventDefault()
    close()
  }
}
watch(
  () => open,
  (value, _, cleanup) => {
    if (!value) return
    document.addEventListener('pointerdown', outside)
    document.addEventListener('keydown', escape)
    cleanup(() => {
      document.removeEventListener('pointerdown', outside)
      document.removeEventListener('keydown', escape)
    })
  },
  { immediate: true },
)
</script>
<template>
  <Teleport to="body">
    <section
      class="queue-panel"
      :class="{ open }"
      id="queuePanel"
      :aria-hidden="!open"
      :inert="!open"
      :aria-label="live ? '传输队列' : '下载队列'"
    >
      <div class="queue-head">
        <div class="queue-head-title">
          <span class="queue-head-icon"
            ><svg
              class="ic"
              width="15"
              height="15"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="1.7"
              stroke-linecap="round"
              stroke-linejoin="round"
            >
              <path d="M12 3v12M7 10l5 5 5-5M5 20h14" /></svg
          ></span>
          <div class="queue-head-copy">
            <div class="queue-title">
              {{ live ? '传输队列' : '下载队列' }}
              <span class="queue-count" id="queueCount">{{ pending }}</span>
            </div>
            <div class="queue-sub">{{ source }} · {{ live ? 'SFTP' : '下载到本机' }}</div>
          </div>
        </div>
        <button
          class="icon-btn"
          id="closeQueue"
          type="button"
          :aria-label="live ? '关闭传输队列' : '关闭下载队列'"
          @click="close"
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
          >
            <path d="M6 6l12 12M18 6 6 18" />
          </svg>
        </button>
      </div>
      <div class="queue-list" id="queueList">
        <div v-if="!tasks.length" class="queue-empty">
          <span class="queue-empty-icon"
            ><svg
              class="ic"
              width="17"
              height="17"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="1.7"
              stroke-linecap="round"
              stroke-linejoin="round"
            >
              <path d="M12 3v12M7 10l5 5 5-5M5 20h14" /></svg></span
          ><b>{{ live ? '暂无传输任务' : '暂无下载任务' }}</b
          ><span v-if="live">在文件视图选择上传，或右键文件下载</span
          ><span v-else>在文件上右键并选择「下载」即可加入队列</span>
        </div>
        <div v-for="task in tasks" :key="task.id" class="queue-item" :data-status="task.status">
          <span class="queue-item-ic" :class="{ folder: task.folder }">
            <svg
              class="ic"
              width="15"
              height="15"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="1.7"
              stroke-linecap="round"
              stroke-linejoin="round"
            >
              <path
                v-if="task.folder"
                d="M3.5 7.5A2.5 2.5 0 0 1 6 5h3.6l2 2.2H18a2.5 2.5 0 0 1 2.5 2.5v6.8A2.5 2.5 0 0 1 18 19H6a2.5 2.5 0 0 1-2.5-2.5Z"
              />
              <template v-else>
                <path
                  d="M6 3.5h7l4.5 4.5V20a.5.5 0 0 1-.5.5H6a.5.5 0 0 1-.5-.5V4a.5.5 0 0 1 .5-.5Z"
                />
                <path d="M13 3.5V8h4.5" />
              </template>
            </svg>
          </span>
          <div class="queue-main">
            <div class="queue-row1">
              <span class="queue-name"
                >{{ 'direction' in task ? (task.direction === 'upload' ? '↑ ' : '↓ ') : ''
                }}{{ task.name }}</span
              ><span class="queue-status">{{
                'direction' in task && task.direction === 'upload' && task.status === 'downloading'
                  ? '上传中'
                  : labels[task.status]
              }}</span>
            </div>
            <div class="queue-path" :title="live ? task.host + ' · ' + task.path : undefined">
              {{ task.host }} · {{ task.path }}
            </div>
            <div v-if="'message' in task && task.status !== 'done'" class="transfer-note">
              {{ task.message }}
              <button
                v-if="task.direction === 'upload' && task.status === 'paused'"
                type="button"
                class="text-btn danger"
                @click="review(task)"
              >
                放弃上传
              </button>
            </div>
            <div class="queue-track">
              <span class="queue-fill" :style="{ width: task.progress + '%' }"></span>
            </div>
            <div class="queue-row2">
              <span class="queue-size">{{ task.size }}</span><span class="queue-pct">{{
                'unknownSize' in task && task.unknownSize ? '—' : Math.round(task.progress) + '%'
              }}</span>
            </div>
          </div>
          <div class="queue-actions">
            <button
              v-if="task.status === 'downloading' || (live && task.status === 'queued')"
              class="queue-btn"
              type="button"
              :data-tooltip="live ? '暂停传输' : '暂停下载'"
              :aria-label="live ? '暂停传输' : '暂停下载'"
              @click="emit('toggle', task.id)"
            >
              <svg class="ic" width="13" height="13" viewBox="0 0 24 24" fill="currentColor">
                <rect x="7" y="5" width="3.5" height="14" rx="1" />
                <rect x="13.5" y="5" width="3.5" height="14" rx="1" />
              </svg>
            </button>
            <button
              v-if="task.status === 'paused'"
              class="queue-btn"
              type="button"
              :data-tooltip="live ? '继续传输' : '继续下载'"
              :aria-label="live ? '继续传输' : '继续下载'"
              @click="emit('toggle', task.id)"
            >
              <svg class="ic" width="13" height="13" viewBox="0 0 24 24" fill="currentColor">
                <path d="m8 5 11 7-11 7Z" />
              </svg>
            </button>
            <button
              class="queue-btn danger"
              type="button"
              :data-tooltip="canCancel(task) ? '取消传输' : '移出队列'"
              :aria-label="canCancel(task) ? '取消传输' : '移出队列'"
              @click="emit('remove', task.id)"
            >
              <svg
                class="ic"
                width="13"
                height="13"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="1.9"
                stroke-linecap="round"
              >
                <path d="M6 6l12 12M18 6 6 18" />
              </svg>
            </button>
          </div>
        </div>
      </div>
      <div class="queue-foot">
        <span class="queue-save-dir" id="queueSaveDir">{{
          live ? '本机路径由系统对话框选择' : '保存到 · ' + directory
        }}</span>
        <button
          class="text-btn danger"
          id="queueClearDone"
          type="button"
          :disabled="tasks.length === pending"
          @click="emit('clear')"
        >
          {{ live ? '清除已结束' : '清除已完成' }}
        </button>
      </div>
    </section>
    <dialog v-if="live" ref="confirm" aria-labelledby="abandonTitle" @close="selected = undefined">
      <form method="dialog">
        <strong id="abandonTitle">放弃上传？</strong>
        <p>
          {{ selected?.host }} · <bdi>{{ selected?.path }}</bdi>
        </p>
        <p>
          将释放本机文件，无法继续上传。远端临时文件不会删除。如需自动清理，请返回并重新连接原主机后取消传输。
        </p>
        <footer>
          <button type="submit" autofocus class="ghost-btn">返回</button>
          <button
            type="submit"
            class="ghost-btn danger"
            @click="selected && emit('abandon', selected.id)"
          >
            确认放弃
          </button>
        </footer>
      </form>
    </dialog>
  </Teleport>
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
p {
  color: var(--text-2);
  overflow-wrap: anywhere;
  margin: 14px 0;
  line-height: 1.65;
}
footer {
  display: flex;
  gap: 10px;
  justify-content: flex-end;
}
dialog .danger,
.transfer-note .danger {
  color: var(--rose);
}
.transfer-note {
  font-size: 11px;
  line-height: 1.45;
  color: var(--text-2);
  white-space: normal;
  overflow-wrap: anywhere;
}
[data-status='failed'] .transfer-note {
  color: var(--amber);
}
</style>
