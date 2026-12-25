<script setup lang="ts">
import { computed } from 'vue'
import FileIcon from './FileIcon.vue'
import { children, fileName, type Entry } from './workspace'

const { path, files, expanded, current, target, listingPath } = defineProps<{
  path: string
  files: ReadonlyMap<string, Entry>
  expanded: ReadonlySet<string>
  current: string
  target?: string | undefined
  listingPath?: string
}>()
const emit = defineEmits<{
  open: [path: string]
  toggle: [path: string]
  menu: [event: MouseEvent, path: string]
}>()
const folder = computed(() => files.get(path))
const entries = computed(() => children(files, path))
const open = computed(() => expanded.has(path))
</script>

<template>
  <div v-if="folder" class="tree-node" :class="{ open }">
    <button
      class="tree-row folder"
      type="button"
      :aria-label="fileName(path)"
      :aria-expanded="open"
      :aria-busy="listingPath === path || undefined"
      :data-path="path"
      :class="{ selected: current === path, 'context-target': target === path }"
      @click="emit('open', path)"
      @contextmenu.prevent.stop="emit('menu', $event, path)"
      @keydown.left.prevent="open && emit('toggle', path)"
      @keydown.right.prevent="!open && emit('toggle', path)"
    >
      <span class="tree-arrow" @click.stop="emit('toggle', path)"
        ><svg
          class="ic"
          width="10"
          height="10"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="2"
          stroke-linecap="round"
          stroke-linejoin="round"
        >
          <path d="m9.5 6.5 5.5 5.5-5.5 5.5" /></svg
      ></span>
      <FileIcon :item="folder" tree />
      <span class="tree-name">{{ folder.name }}</span>
      <span v-if="listingPath === path" class="tree-count" aria-label="正在读取目录">…</span>
      <span v-else-if="open" class="tree-count">{{ entries.length }}</span>
    </button>
    <div v-if="open" class="tree-children">
      <template v-for="entry in entries" :key="entry.path">
        <FileTree
          v-if="entry.saved === null"
          :files
          :current
          :expanded
          :target
          :listing-path
          :path="entry.path"
          @open="emit('open', $event)"
          @toggle="emit('toggle', $event)"
          @menu="(event, item) => emit('menu', event, item)"
        />
        <button
          v-else
          class="tree-row leaf"
          type="button"
          :data-path="entry.path"
          :data-file="entry.name"
          :class="{
            selected: current === entry.path,
            dirty: entry.draft !== undefined,
            'context-target': target === entry.path,
          }"
          @click="emit('open', entry.path)"
          @contextmenu.prevent.stop="emit('menu', $event, entry.path)"
        >
          <span class="tree-arrow empty"></span><FileIcon :item="entry" tree />
          <span class="tree-name">{{ entry.name }}</span>
        </button>
      </template>
    </div>
  </div>
</template>
