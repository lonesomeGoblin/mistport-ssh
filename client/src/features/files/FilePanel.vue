<script setup lang="ts">
import { computed, useTemplateRef, watchPostEffect } from 'vue'
import { children, type Entry } from './workspace'
import type { RemoteEntry } from '../../gateways/sftp'
import FolderList from './FolderList.vue'
import CodeEditor from './CodeEditor.vue'

const { files, current, target, remote } = defineProps<{
  files: ReadonlyMap<string, Entry>
  current: Entry
  target?: string
  remote?: { writing: boolean; blocked: boolean; metadata: ReadonlyMap<string, RemoteEntry> }
}>()
const emit = defineEmits<{
  open: [path: string]
  up: []
  menu: [event: MouseEvent, path?: string]
  edit: [text: string]
  save: []
  revert: []
}>()
const crumbs = useTemplateRef<HTMLElement>('crumbs')
const parts = computed(() => {
  const segments = current.path.split('/').filter(Boolean)
  return segments.map((name, index) => ({
    name,
    path: '/' + segments.slice(0, index + 1).join('/'),
  }))
})
const entries = computed(() => children(files, current.path))
watchPostEffect(() => {
  if (current.path && crumbs.value) crumbs.value.scrollLeft = crumbs.value.scrollWidth
})
</script>
<template>
  <section
    class="view view-files"
    data-view-panel="files"
    id="panel-files"
    role="tabpanel"
    aria-label="文件"
  >
    <div class="file-toolbar">
      <button
        class="icon-btn"
        id="folderUp"
        aria-label="上一级目录"
        data-tooltip="上一级目录"
        :disabled="current.path === '/'"
        @click="emit('up')"
      >
        <svg
          width="15"
          height="15"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="1.8"
          stroke-linecap="round"
          stroke-linejoin="round"
        >
          <path d="M12 20V4m-7 7 7-7 7 7" />
        </svg>
      </button>
      <div ref="crumbs" class="pathbar" :data-tooltip="current.path">
        <button class="path-root" @click="emit('open', '/')">/</button>
        <template v-for="(part, index) in parts" :key="part.path">
          <span v-if="index" class="path-sep">/</span>
          <button
            class="path-seg"
            :class="{ current: part.path === current.path }"
            @click="emit('open', part.path)"
          >
            {{ part.name }}
          </button>
        </template>
      </div>
      <slot name="tools" />
      <span class="file-menu-hint" v-if="current.saved === null && !remote">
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
          <rect x="7" y="3" width="10" height="18" rx="5" />
          <path d="M12 7v4" />
        </svg>
        右键文件或空白处查看更多操作
      </span>
    </div>
    <slot name="feedback" />
    <div class="files-body">
      <FolderList
        v-if="current.saved === null"
        :key="current.path"
        :entries
        :metadata="remote?.metadata"
        :target
        @open="emit('open', $event)"
        @menu="(event, path) => emit('menu', event, path)"
      />
      <CodeEditor
        v-else
        :key="current.path"
        :entry="current"
        :remote
        @edit="emit('edit', $event)"
        @save="emit('save')"
        @revert="emit('revert')"
      />
    </div>
  </section>
</template>
