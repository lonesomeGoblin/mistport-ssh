<script setup lang="ts">
import { useTemplateRef } from 'vue'
defineProps<{
  home: boolean
  hasTabs: boolean
  stopped?: boolean
  pending: number
  aiHidden: boolean
  queued: boolean
}>()
const emit = defineEmits<{
  resume: []
  home: []
  create: []
  theme: []
  queue: []
  toggle: []
  disconnect: []
}>()
const fixture = import.meta.env.MODE === 'fixture'
const queueTitle = fixture ? '下载队列' : '传输队列'
const query = defineModel<string>('query', { required: true })
const input = useTemplateRef('input')
function focusSearch() {
  input.value?.focus()
  input.value?.select()
}
defineExpose({ focusSearch })
</script>
<template>
  <header class="titlebar">
    <div class="titlebar-left">
      <img class="app-mark mistport-logo" src="../assets/mistport.svg" alt="" />
      <span class="app-name">Mistport</span><span class="app-sub">SSH</span>
      <button class="ghost-btn" id="backHome" :disabled="home" @click="emit('home')">
        {{ home ? '连接中心' : '← 连接中心' }}
      </button>
      <button
        type="button"
        v-if="!fixture && home && hasTabs"
        class="ghost-btn"
        @click="emit('resume')"
      >
        返回工作台
      </button>
      <span v-else class="local-pill">{{
        home ? '本地工作区' : fixture ? '模拟工作台' : '工作台'
      }}</span>
    </div>
    <div class="command-bar" role="search" @click="input?.focus()">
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
      <input
        ref="input"
        id="findHost"
        v-model="query"
        type="search"
        aria-label="搜索连接"
        placeholder="搜索主机、地址、用户名或标签…"
      />
      <span class="kbd">Ctrl K</span>
    </div>
    <div class="titlebar-right">
      <button
        v-if="fixture || !home"
        class="ghost-btn queue-toggle"
        id="openQueue"
        type="button"
        :aria-label="queueTitle"
        :data-tooltip="queueTitle"
        :aria-expanded="queued"
        :class="{ active: queued }"
        @click="emit('queue')"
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
          <path d="M12 3v12M7 10l5 5 5-5M5 20h14" />
        </svg>
        <span class="ghost-btn-label">{{ queueTitle }}</span>
        <span v-if="pending" class="queue-badge" id="queueBadge">{{ pending }}</span>
      </button>
      <button
        class="ghost-btn"
        id="openThemeTop"
        aria-label="主题"
        type="button"
        @click="emit('theme')"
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
          <circle cx="13.5" cy="6.5" r=".6" fill="currentColor" stroke="none" />
          <circle cx="17.5" cy="10.5" r=".6" fill="currentColor" stroke="none" />
          <circle cx="8.5" cy="7.5" r=".6" fill="currentColor" stroke="none" />
          <circle cx="6.5" cy="12.5" r=".6" fill="currentColor" stroke="none" />
          <path
            d="M12 2C6.5 2 2 6.5 2 12s4.5 10 10 10c.93 0 1.7-.75 1.7-1.68 0-.44-.18-.85-.45-1.15-.28-.3-.45-.7-.45-1.17 0-.93.75-1.68 1.68-1.68H16c3.31 0 6-2.69 6-6 0-4.97-4.5-8.32-10-8.32Z"
          /></svg
        ><span class="ghost-btn-label">主题</span>
      </button>
      <button id="createHost" class="ghost-btn" @click="emit('create')">＋ 新建连接</button>
      <button
        v-if="fixture || !home"
        class="ghost-btn ai-toggle-btn"
        :class="{ active: !aiHidden }"
        id="toggleAiPanel"
        type="button"
        :aria-label="aiHidden ? '显示 AI 助手' : '隐藏 AI 助手'"
        :data-tooltip="aiHidden ? '显示 AI 助手' : '隐藏 AI 助手'"
        aria-controls="aiPanel"
        :aria-expanded="!aiHidden"
        @click="emit('toggle')"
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
            d="M9.937 15.5A2 2 0 0 0 8.5 14.063l-6.135-1.582a.5.5 0 0 1 0-.962L8.5 9.936A2 2 0 0 0 9.937 8.5l1.582-6.135a.5.5 0 0 1 .963 0L14.063 8.5A2 2 0 0 0 15.5 9.937l6.135 1.581a.5.5 0 0 1 0 .964L15.5 14.063a2 2 0 0 0-1.437 1.437l-1.582 6.135a.5.5 0 0 1-.963 0z"
          />
          <path d="M20 3v4M22 5h-4M4 17v2M5 18H3" /></svg
        ><span class="ghost-btn-label">AI 助手</span>
      </button>
      <button class="ghost-btn" id="endHost" :disabled="stopped" @click="emit('disconnect')">
        <svg
          class="ctx-icon-svg"
          width="15"
          height="15"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="1.7"
          stroke-linecap="round"
          stroke-linejoin="round"
        >
          <path d="M12 3v9" />
          <path d="M6.5 7.5a8 8 0 1 0 11 0" /></svg
        >断开连接
      </button>
    </div>
  </header>
</template>
