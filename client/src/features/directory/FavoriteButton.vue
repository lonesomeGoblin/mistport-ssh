<script setup lang="ts">
import { computed } from 'vue'
import type { Host } from '../../domain/types'
import { starPath } from './icons'

const props = defineProps<{ host: Host; removesRow?: boolean }>()
const emit = defineEmits<{ toggle: [id: string] }>()
const action = computed(() => (props.host.favorite ? '取消收藏' : '加入收藏'))
function toggle(event: MouseEvent) {
  // Removing a row shifts the next host's star underneath the second click.
  if (props.removesRow && event.detail > 1) return
  emit('toggle', props.host.id)
}
</script>

<template>
  <button
    type="button"
    class="conn-icon-btn dir-star"
    :class="{ marked: host.favorite }"
    :aria-label="action + ' ' + host.name"
    :data-tooltip="action"
    :aria-pressed="host.favorite"
    :data-star="host.id"
    @click.stop="toggle"
    @dblclick.stop
  >
    <svg
      class="ic"
      width="15"
      height="15"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="1.65"
      stroke-linejoin="round"
      stroke-linecap="round"
      aria-hidden="true"
    >
      <path :d="starPath" />
    </svg>
  </button>
</template>
