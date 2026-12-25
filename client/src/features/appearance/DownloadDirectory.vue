<script setup lang="ts">
import { shallowRef } from 'vue'
import { downloadDirectory } from '../../gateways/transfer'

const { fixture } = defineProps<{ fixture: boolean }>()
const emit = defineEmits<{ directory: [name: string]; notify: [message: string] }>()
const selected = shallowRef('')
const busy = shallowRef(false)
async function preview() {
  if (!('showDirectoryPicker' in window) || typeof window.showDirectoryPicker !== 'function') {
    emit('notify', '当前环境无法选择目录')
    return
  }
  const handle: unknown = await window.showDirectoryPicker({ mode: 'read' })
  if (
    !handle ||
    typeof handle !== 'object' ||
    !('name' in handle) ||
    typeof handle.name !== 'string'
  )
    throw new Error('无法识别目录')
  return handle.name
}

async function change(event: MouseEvent, action: 'choose' | 'reset') {
  if (!event.isTrusted || busy.value) return
  busy.value = true
  try {
    const name = fixture
      ? action === 'reset'
        ? ''
        : await preview()
      : await downloadDirectory(action)
    if (name === undefined) return
    selected.value = name
    if (fixture) emit('directory', name || 'Downloads')
  } catch (error) {
    if (error instanceof DOMException && error.name === 'AbortError') return
    emit('notify', !fixture && error instanceof Error ? error.message : '无法选择下载目录')
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <section class="ds">
    <div class="ds-title">
      <span class="ds-title-label">下载目录</span
      ><span class="saved-tag"><span class="dot"></span>仅当前窗口</span>
    </div>
    <div class="dl-dir-card" id="dlDirCard" :class="{ 'has-dir': selected }">
      <span class="dl-dir-icon">
        <svg
          class="ic"
          width="18"
          height="18"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="1.7"
          stroke-linecap="round"
          stroke-linejoin="round"
        >
          <path
            d="M3.5 7.5A2.5 2.5 0 0 1 6 5h3.6l2 2.2H18a2.5 2.5 0 0 1 2.5 2.5v6.8A2.5 2.5 0 0 1 18 19H6a2.5 2.5 0 0 1-2.5-2.5Z"
          />
        </svg>
      </span>
      <div class="dl-dir-info">
        <div class="dl-dir-name" id="downloadDirName">
          {{ selected || (fixture ? 'Downloads' : '每次选择') }}
        </div>
        <div class="dl-dir-status" id="downloadDirStatus">
          {{ selected ? '已选择目录' : fixture ? '默认下载目录' : '由系统对话框确认' }}
        </div>
      </div>
    </div>
    <div class="download-dir-actions" role="group" aria-label="下载目录操作">
      <button
        class="download-dir-action primary"
        id="chooseDownloadDir"
        :disabled="busy"
        @click="change($event, 'choose')"
      >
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
            d="M3.5 7.5A2.5 2.5 0 0 1 6 5h3.6l2 2.2H18a2.5 2.5 0 0 1 2.5 2.5v6.8A2.5 2.5 0 0 1 18 19H6a2.5 2.5 0 0 1-2.5-2.5Z"
          />
        </svg>
        <span class="download-dir-action-label">更改目录</span>
      </button>
      <button
        class="download-dir-action"
        id="restoreDownloadDir"
        :disabled="!selected || busy"
        @click="change($event, 'reset')"
      >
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
          <path d="M3 12a9 9 0 1 0 3-6.7L3 8" />
          <path d="M3 3v5h5" />
        </svg>
        <span class="download-dir-action-label">恢复默认目录</span>
      </button>
    </div>
    <div class="dl-dir-note">
      {{
        fixture
          ? '当前版本仅预览目录名称，不会写入文件。'
          : '下载时仍需确认新文件名。更改目录只影响新任务，刷新或退出后恢复每次选择。'
      }}
    </div>
  </section>
</template>
