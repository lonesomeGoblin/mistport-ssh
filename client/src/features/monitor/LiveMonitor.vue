<script setup lang="ts">
import ResourceGrid from './ResourceGrid.vue'
import { useMonitor } from './useMonitor'

const { sessionId, host } = defineProps<{ sessionId: string; host: string }>()
const { sample, status, busy, available, refresh } = useMonitor(() => sessionId)
</script>

<template>
  <ResourceGrid class="active" :host :sample :status :busy :available @refresh="refresh" />
</template>
