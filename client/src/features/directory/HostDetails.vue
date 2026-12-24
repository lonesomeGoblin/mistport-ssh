<script setup lang="ts">
import { computed } from 'vue'
import type { Host } from '../../domain/types'
import { authLabel } from './hosts'
import FavoriteButton from './FavoriteButton.vue'
import HostSummary from './HostSummary.vue'

const props = defineProps<{
  fixture: boolean
  host?: Host
  jumpName: string
  connected: boolean
  open: boolean
}>()
const emit = defineEmits<{
  dismiss: []
  edit: [host: Host]
  enter: [id: string]
  disconnect: [id: string]
  favorite: [id: string]
}>()
const details = computed(() => {
  const host = props.host
  if (!host) return {}
  return {
    分组: host.group,
    主机地址: host.host,
    端口: host.port,
    用户名: host.user,
    认证方式: authLabel(host),
    跳板机: props.jumpName || '无',
    标签: host.tags || '—',
  }
})
</script>

<template>
  <aside
    class="glass-panel dir-preview"
    id="hostDetails"
    :inert="!open"
    :aria-hidden="!open"
    aria-label="连接详情"
  >
    <div class="dir-title">
      连接详情
      <button
        class="ghost-btn"
        id="dirClose"
        aria-label="关闭连接详情"
        data-tooltip="关闭 · Esc"
        @click="emit('dismiss')"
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
          aria-hidden="true"
        >
          <path d="M6 6l12 12M6 18 18 6" />
        </svg>
      </button>
    </div>
    <div id="dirDetail">
      <template v-if="host">
        <div class="dir-subject">
          <HostSummary :host="host" />
          <FavoriteButton :host="host" @toggle="emit('favorite', $event)" />
        </div>
        <dl>
          <template v-for="(value, key) in details" :key="key">
            <dt>{{ key }}</dt>
            <dd>{{ value }}</dd>
          </template>
        </dl>
        <div>
          <div class="section-head">连接路径</div>
          <div class="dir-path">
            <span>本机</span><span v-if="jumpName">{{ jumpName }}</span
            ><span>{{ host.name }}</span>
          </div>
        </div>
      </template>
      <span v-else class="dir-empty">请选择一台主机</span>
    </div>
    <div class="dir-actions">
      <button
        type="button"
        class="side-btn"
        id="dirEdit"
        :disabled="!host || (!fixture && connected)"
        :title="!fixture && connected ? '断开连接后可编辑配置' : undefined"
        @click="host && emit('edit', host)"
      >
        <svg
          class="ic"
          width="13"
          height="13"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="1.8"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
        >
          <path d="M4 20h4l10.5-10.5a2.1 2.1 0 0 0-3-3L5 17v3Z" />
          <path d="m13.5 6.5 4 4" />
        </svg>
        编辑配置
      </button>
      <button
        type="button"
        class="side-btn"
        id="dirDisconnect"
        :disabled="!connected"
        @click="host && emit('disconnect', host.id)"
      >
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
          aria-hidden="true"
        >
          <path d="M12 3v9" />
          <path d="M6.5 7.5a8 8 0 1 0 11 0" />
        </svg>
        断开连接
      </button>
      <button
        type="button"
        class="primary-btn"
        id="dirStart"
        :disabled="!host"
        @click="host && emit('enter', host.id)"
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
          <path d="M4 5l7 7-7 7M12 19h8" />
        </svg>
        <span>{{ connected ? '返回工作台' : fixture ? '连接并打开终端' : '核对主机指纹' }}</span>
      </button>
    </div>
  </aside>
</template>
