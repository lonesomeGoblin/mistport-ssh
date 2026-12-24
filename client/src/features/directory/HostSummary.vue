<script setup lang="ts">
import type { Host } from '../../domain/types'
import { login } from './hosts'

defineProps<{ host: Host }>()
</script>

<template>
  <div class="dir-subject">
    <span class="conn-row-ic">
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
        aria-hidden="true"
      >
        <rect x="4" y="4" width="16" height="6.5" rx="2" />
        <rect x="4" y="13.5" width="16" height="6.5" rx="2" />
        <path d="M8 7.25h.01M8 16.75h.01M12 7.25h4M12 16.75h4" />
      </svg>
    </span>
    <div class="host-info">
      <span class="host-name">{{ host.name }}</span>
      <span class="host-meta">{{ login(host) }}</span>
    </div>
  </div>
</template>
