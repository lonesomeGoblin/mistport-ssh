<script setup lang="ts">
import { shallowRef } from 'vue'

const emit = defineEmits<{ directory: [name: string]; notify: [message: string] }>()
const selected = shallowRef('')
const busy = shallowRef(false)
function choose(name: string) {
  selected.value = name
  emit('directory', name || 'Downloads')
}
async function pick() {
  if (!('showDirectoryPicker' in window) || typeof window.showDirectoryPicker !== 'function') {
    emit('notify', '当前环境无法选择目录')
    return
  }
  busy.value = true
  try {
    // This stage previews the selected name only. No write permission is requested.
    const handle: unknown = await window.showDirectoryPicker({ mode: 'read' })
    if (
      !handle ||
      typeof handle !== 'object' ||
      !('name' in handle) ||
      typeof handle.name !== 'string'
    ) {
      emit('notify', '无法识别目录')
      return
    }
    choose(handle.name)
  } catch (error) {
    if (!(error instanceof DOMException && error.name === 'AbortError'))
      emit('notify', '无法选择下载目录')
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
        <div class="dl-dir-name" id="downloadDirName">{{ selected || 'Downloads' }}</div>
        <div class="dl-dir-status" id="downloadDirStatus">
          {{ selected ? '已选择目录' : '默认下载目录' }}
        </div>
      </div>
    </div>
    <div class="download-dir-actions" role="group" aria-label="下载目录操作">
      <button
        class="download-dir-action primary"
        id="chooseDownloadDir"
        :disabled="busy"
        @click="pick"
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
        @click="choose('')"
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
    <div class="dl-dir-note">当前版本仅预览目录名称，不会写入文件。</div>
  </section>
</template>
