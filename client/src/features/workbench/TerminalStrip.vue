<script setup lang="ts">
import { computed, useTemplateRef, watch, nextTick } from 'vue'
import type { Terminal } from '../../domain/types'
const { tabs, activeId, searching, menuOpen, visible } = defineProps<{
  tabs: Terminal[]
  activeId: string
  searching: boolean
  menuOpen: boolean
  visible: boolean
}>()
const emit = defineEmits<{
  activate: [id: string]
  close: [id: string]
  add: []
  search: []
  menu: [event: MouseEvent]
}>()
const singleLive = computed(() => tabs.filter((tab) => !tab.stopped).length === 1)
const strip = useTemplateRef<HTMLElement>('strip')
watch(
  () => [activeId, visible],
  async () => {
    if (!visible) return
    await nextTick()
    strip.value
      ?.querySelector('.tab.active')
      ?.scrollIntoView({ inline: 'nearest', block: 'nearest' })
  },
  { immediate: true },
)
</script>
<template>
  <div class="tabs">
    <div class="tab-scroll" id="tabScroll" role="tablist" aria-label="终端标签" ref="strip">
      <button
        v-for="tab in tabs"
        :key="tab.id"
        class="tab"
        :class="{ active: tab.id === activeId }"
        type="button"
        role="tab"
        :aria-selected="tab.id === activeId"
        :aria-label="tab.label"
        :data-session-id="tab.id"
        @click="emit('activate', tab.id)"
        @keydown.delete.prevent="emit('close', tab.id)"
      >
        <span class="tab-dot" :class="{ offline: tab.stopped }"></span>
        <span class="tab-label">{{ tab.label }}</span>
        <span
          class="tab-close"
          role="button"
          :aria-label="'关闭终端 ' + tab.label"
          :class="{ protected: singleLive && !tab.stopped }"
          :data-tooltip="singleLive && !tab.stopped ? '至少保留一个终端' : '关闭终端'"
          @click.stop="emit('close', tab.id)"
          ><svg
            class="ic"
            width="11"
            height="11"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.8"
            stroke-linecap="round"
          >
            <path d="M6 6l12 12M18 6 6 18" /></svg
        ></span>
      </button>
    </div>
    <button
      class="icon-btn new-tab-btn"
      id="newTabBtn"
      type="button"
      aria-label="新建终端"
      data-tooltip="新建终端"
      @click="emit('add')"
    >
      <svg
        class="ic"
        width="15"
        height="15"
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        stroke-width="1.8"
        stroke-linecap="round"
      >
        <path d="M12 5v14M5 12h14" />
      </svg>
    </button>
    <span class="tabs-spacer"></span>
    <button
      class="icon-btn"
      :class="{ active: searching }"
      id="termSearchBtn"
      type="button"
      aria-label="搜索终端"
      data-tooltip="搜索终端"
      @click="emit('search')"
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
        <circle cx="11" cy="11" r="6.5" />
        <path d="m20 20-3.6-3.6" />
      </svg>
    </button>
    <button
      class="icon-btn"
      id="termMoreBtn"
      type="button"
      aria-label="更多操作"
      data-tooltip="更多操作"
      aria-haspopup="menu"
      :aria-expanded="menuOpen"
      @click="emit('menu', $event)"
    >
      <svg class="ic" width="15" height="15" viewBox="0 0 24 24" fill="currentColor">
        <circle cx="5" cy="12" r="1.4" />
        <circle cx="12" cy="12" r="1.4" />
        <circle cx="19" cy="12" r="1.4" />
      </svg>
    </button>
  </div>
</template>
