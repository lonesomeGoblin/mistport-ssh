<script setup lang="ts">
import type { Model } from './models'
defineProps<{ type: Model['providerType'] }>()
</script>

<template>
  <svg
    v-if="type === 'local'"
    class="ic"
    width="16"
    height="16"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.7"
    stroke-linecap="round"
    stroke-linejoin="round"
  >
    <rect x="7" y="7" width="10" height="10" rx="2" />
    <path d="M9 3v3M15 3v3M9 18v3M15 18v3M3 9h3M3 15h3M18 9h3M18 15h3" />
  </svg>
  <svg
    v-else
    class="ic"
    width="16"
    height="16"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.7"
    stroke-linecap="round"
    stroke-linejoin="round"
  >
    <path d="M7 18h10a4 4 0 0 0 .5-7.97A5.5 5.5 0 0 0 6.8 9.6 4.2 4.2 0 0 0 7 18Z" />
  </svg>
</template>
