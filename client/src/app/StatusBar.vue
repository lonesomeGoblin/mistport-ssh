<script setup lang="ts">
defineProps<{
  home: boolean
  stopped?: boolean
  viaJump: boolean
  connections: number
  count: number
  theme: string
}>()
const fixture = import.meta.env.MODE === 'fixture'
</script>
<template>
  <footer class="statusbar">
    <div class="status-group">
      <span class="dot" :class="{ amber: !home && stopped }"></span
      ><span class="status-text" id="statusConnectionText">{{
        home ? (connections ? connections + ' 个连接' : '未连接') : stopped ? '已退出' : '已连接'
      }}</span>
      <span class="sep"></span
      ><span class="status-text" id="statusSessionCount">{{ count }} 个终端</span>
      <span class="sep"></span
      ><svg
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
        <path d="M12 3 5 6v5.5c0 4.2 2.8 7.8 7 9 4.2-1.2 7-4.8 7-9V6Z" />
        <path d="m9 12 2 2 4-4" />
      </svg>
      <span class="status-text">{{
        fixture
          ? '模拟环境 · 不连接真实主机'
          : home
            ? '开发版 · SSH'
            : viaJump
              ? '开发版 · SSH 单跳'
              : '开发版 · SSH 直连'
      }}</span>
      <span class="sep"></span
      ><svg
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
        <circle cx="13.5" cy="6.5" r=".6" fill="currentColor" stroke="none" />
        <circle cx="17.5" cy="10.5" r=".6" fill="currentColor" stroke="none" />
        <circle cx="8.5" cy="7.5" r=".6" fill="currentColor" stroke="none" />
        <circle cx="6.5" cy="12.5" r=".6" fill="currentColor" stroke="none" />
        <path
          d="M12 2C6.5 2 2 6.5 2 12s4.5 10 10 10c.93 0 1.7-.75 1.7-1.68 0-.44-.18-.85-.45-1.15-.28-.3-.45-.7-.45-1.17 0-.93.75-1.68 1.68-1.68H16c3.31 0 6-2.69 6-6 0-4.97-4.5-8.32-10-8.32Z"
        />
      </svg>
      <span class="status-text"
        >主题 · <span class="status-theme-name" id="statusTheme">{{ theme }}</span></span
      >
    </div>
    <div v-if="fixture" class="status-group terminal-status">
      <span class="status-key">编码</span><span class="status-text">UTF-8</span>
      <span class="sep"></span><span class="status-text">xterm-256color</span>
      <span class="sep"></span><span class="status-text">132 × 38</span>
    </div>
  </footer>
</template>
