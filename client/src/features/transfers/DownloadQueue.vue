<script setup lang="ts">
import { computed, watch } from 'vue'
import type { Transfer } from './queue'
const {
  tasks,
  open,
  pending,
  host,
  directory = 'Downloads',
} = defineProps<{
  tasks: Transfer[]
  open: boolean
  pending: number
  host: string
  directory?: string
}>()
const emit = defineEmits<{ close: []; toggle: [id: number]; remove: [id: number]; clear: [] }>()
const labels = { downloading: '下载中', queued: '等待中', paused: '已暂停', done: '已完成' }
const source = computed(() => {
  const hosts = new Set(tasks.map((task) => task.host))
  return hosts.size > 1 ? '多个主机' : (tasks[0]?.host ?? host)
})
function outside(event: PointerEvent) {
  if (event.target instanceof Element && !event.target.closest('#queuePanel,#openQueue'))
    emit('close')
}
function close() {
  emit('close')
  document.getElementById('openQueue')?.focus({ preventScroll: true })
}
function escape(event: KeyboardEvent) {
  if (event.key === 'Escape' && !event.defaultPrevented) {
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
      aria-label="下载队列"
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
              下载队列 <span class="queue-count" id="queueCount">{{ pending }}</span>
            </div>
            <div class="queue-sub">{{ source }} · 下载到本机</div>
          </div>
        </div>
        <button
          class="icon-btn"
          id="closeQueue"
          type="button"
          aria-label="关闭下载队列"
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
          ><b>暂无下载任务</b><span>在文件上右键并选择「下载」即可加入队列</span>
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
              <span class="queue-name">{{ task.name }}</span><span class="queue-status">{{
                labels[task.status]
              }}</span>
            </div>
            <div class="queue-path">{{ task.host }} · {{ task.path }}</div>
            <div class="queue-track">
              <span class="queue-fill" :style="{ width: task.progress + '%' }"></span>
            </div>
            <div class="queue-row2">
              <span class="queue-size">{{ task.size }}</span><span class="queue-pct"
                >{{ Math.round(task.progress) }}%</span
              >
            </div>
          </div>
          <div class="queue-actions">
            <button
              v-if="task.status === 'downloading'"
              class="queue-btn"
              type="button"
              data-tooltip="暂停下载"
              aria-label="暂停下载"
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
              data-tooltip="继续下载"
              aria-label="继续下载"
              @click="emit('toggle', task.id)"
            >
              <svg class="ic" width="13" height="13" viewBox="0 0 24 24" fill="currentColor">
                <path d="m8 5 11 7-11 7Z" />
              </svg>
            </button>
            <button
              class="queue-btn danger"
              type="button"
              data-tooltip="移出队列"
              aria-label="移出队列"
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
        <span class="queue-save-dir" id="queueSaveDir">保存到 · {{ directory }}</span>
        <button
          class="text-btn danger"
          id="queueClearDone"
          type="button"
          :disabled="tasks.length === pending"
          @click="emit('clear')"
        >
          清除已完成
        </button>
      </div>
    </section>
  </Teleport>
</template>
