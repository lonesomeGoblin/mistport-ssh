<script setup lang="ts">
import { computed } from 'vue'
import type { Entry } from './workspace'

type IconItem =
  Pick<Entry, 'name' | 'saved'> | { name: string; kind: 'directory' | 'file' | 'other' }
const { item, tree } = defineProps<{ item: IconItem; tree?: boolean }>()
const kind = computed(() => {
  if ('kind' in item ? item.kind === 'directory' : item.saved === null) return 'folder'
  if (item.name === '.env') return 'env'
  if (item.name.endsWith('.lock') || item.name === '.package-lock.json') return 'lock'
  if (item.name.endsWith('.json')) return 'json'
  if (item.name.endsWith('.conf')) return 'conf'
  return /\.(?:ts|js|vue|html)$/.test(item.name) ? 'code' : 'text'
})
const size = computed(() => (kind.value === 'folder' ? 14 : 13))
</script>
<template>
  <span :class="[tree ? 'tree-ic' : 'file-ic', kind]">
    <svg
      class="ic"
      :width="size"
      :height="size"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="1.7"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
    >
      <path
        v-if="kind === 'folder'"
        d="M3.5 7.5A2.5 2.5 0 0 1 6 5h3.6l2 2.2H18a2.5 2.5 0 0 1 2.5 2.5v6.8A2.5 2.5 0 0 1 18 19H6a2.5 2.5 0 0 1-2.5-2.5Z"
      />
      <template v-else-if="kind === 'env'">
        <path
          d="M19.5 9.5a5 5 0 0 1-6.9 4.7l-5.4 5.4-2.4-2.4 1.9-1.9-1.3-1.3 2.5-2.5 1.3 1.3 1.9-1.9a5 5 0 0 1 8.4-1.4Z"
        />
        <circle cx="16.5" cy="7.5" r=".8" fill="currentColor" stroke="none" />
      </template>
      <path
        v-else-if="kind === 'json'"
        d="M8 5c-2 0-2 2-2 3s0 2-2 2 2 1 2 2 0 3 2 3M16 5c2 0 2 2 2 3s0 2 2 2-2 1-2 2 0 3-2 3"
      />
      <path v-else-if="kind === 'lock'" d="M8 10V7a4 4 0 0 1 8 0v3M6 10h12v9.5H6Z" />
      <template v-else>
        <path d="M6 3.5h7l4.5 4.5V20a.5.5 0 0 1-.5.5H6a.5.5 0 0 1-.5-.5V4a.5.5 0 0 1 .5-.5Z" />
        <path :d="kind === 'text' ? 'M13 3.5V8h4.5M8 12h7M8 15.5h5' : 'M13 3.5V8h4.5'" />
      </template>
    </svg>
  </span>
</template>
