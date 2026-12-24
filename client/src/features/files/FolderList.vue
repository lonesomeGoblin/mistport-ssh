<script setup lang="ts">
import { sizeOf, type Entry } from './workspace'
import FileIcon from './FileIcon.vue'

defineProps<{ entries: Entry[]; target?: string | undefined }>()
const emit = defineEmits<{ open: [path: string]; menu: [event: MouseEvent, path?: string] }>()
</script>
<template>
  <section class="list-panel" aria-label="文件列表">
    <div class="list-head">
      <div class="file-head">
        <span class="file-head-cell file-head-name">名称</span
        ><span class="file-head-cell file-head-size">大小</span
        ><span class="file-head-cell file-head-date">修改时间</span
        ><span class="file-head-cell file-head-perm">权限</span>
      </div>
    </div>
    <div class="file-rows" @contextmenu.prevent="emit('menu', $event)">
      <button
        v-for="entry in entries"
        :key="entry.path"
        class="file-row"
        type="button"
        :aria-label="entry.name"
        :class="{ dirty: entry.draft !== undefined, 'context-target': target === entry.path }"
        :data-path="entry.path"
        :data-file="entry.name"
        @click="emit('open', entry.path)"
        @contextmenu.prevent.stop="emit('menu', $event, entry.path)"
      >
        <span class="file-name"><FileIcon :item="entry" />{{ entry.name }}</span>
        <span class="file-size">{{ sizeOf(entry) }}</span>
        <span class="file-date">{{ entry.modified ?? '12-21 10:23' }}</span>
        <span class="file-perm">{{
          entry.saved === null ? 'drwxr-xr-x' : entry.name === '.env' ? '-rw-------' : '-rw-r--r--'
        }}</span>
      </button>
    </div>
    <div class="file-statusbar">
      <span class="selected-info" id="fileSelected">{{ entries.length }} 项 · 单击打开</span
      ><span class="status-right">SFTP · 模拟目录</span>
    </div>
  </section>
</template>
