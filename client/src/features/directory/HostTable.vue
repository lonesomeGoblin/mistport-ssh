<script setup lang="ts">
import { useTemplateRef } from 'vue'
import type { Host } from '../../domain/types'
import type { LoadState } from './useProfiles'
import { authLabel, favorites, scopes } from './hosts'
import FavoriteButton from './FavoriteButton.vue'
import HostSummary from './HostSummary.vue'

defineProps<{
  fixture: boolean
  rows: Host[]
  loadState: LoadState
  pickedId?: string
  live: ReadonlySet<string>
  detailsOpen: boolean
  recentFirst: boolean
  scope: string
}>()
const date = new Intl.DateTimeFormat('zh-CN', { year: 'numeric', month: '2-digit', day: '2-digit' })
function lastUsed(host: Host) {
  return host.used || (host.order ? date.format(host.order) : '从未连接')
}

const emit = defineEmits<{
  inspect: [id: string]
  retry: []
  enter: [id: string]
  favorite: [id: string]
  sort: []
  changeScope: [scope: string]
}>()
const list = useTemplateRef<HTMLDivElement>('list')

function selectScope(event: Event) {
  if (event.target instanceof HTMLSelectElement) emit('changeScope', event.target.value)
}

function revealSelection(focus: boolean) {
  const chosen = list.value?.querySelector<HTMLElement>('.chosen')
  chosen?.scrollIntoView({ block: 'nearest' })
  if (focus) chosen?.querySelector<HTMLElement>('.dir-subject')?.focus({ preventScroll: true })
  return Boolean(chosen)
}

defineExpose({ revealSelection })
</script>

<template>
  <main class="glass-panel dir-main">
    <div class="dir-title">
      <span id="dirName">{{ scope }}</span>
      <span id="dirCount" class="count-pill">{{ rows.length }}</span>
      <select id="dirFilter" aria-label="选择分组" :value="scope" @change="selectScope">
        <option v-for="group in scopes" :key="group">{{ group }}</option>
      </select>
      <button class="ghost-btn" id="dirSort" @click="emit('sort')">
        {{ recentFirst ? '上次连接 ↓' : '主机名称 ↑' }}
      </button>
    </div>
    <div class="dir-line headings">
      <span>主机 / 登录地址</span><span>分组</span><span>认证方式</span><span>上次连接</span>
    </div>
    <div id="dirRows" ref="list" aria-label="主机列表">
      <div
        v-for="host in rows"
        :key="host.id"
        class="dir-line"
        tabindex="-1"
        :class="{ chosen: pickedId === host.id }"
        :data-host="host.id"
        @click="emit('inspect', host.id)"
        @dblclick="emit('enter', host.id)"
      >
        <HostSummary
          :host="host"
          role="button"
          tabindex="0"
          aria-controls="hostDetails"
          :aria-expanded="detailsOpen && pickedId === host.id"
        />
        <span class="conn-group-tag">{{ host.group }}</span>
        <span class="conn-auth">{{ authLabel(host) }}</span>
        <span
          class="last-used"
          :class="{ live: live.has(host.id) }"
          :title="!fixture && host.order ? new Date(host.order).toLocaleString('zh-CN') : undefined"
        >
          {{ live.has(host.id) ? '已连接' : lastUsed(host) }}
        </span>
        <FavoriteButton
          :host="host"
          :removes-row="scope === favorites"
          @toggle="emit('favorite', $event)"
        />
      </div>
      <div v-if="loadState === 'loading'" class="conn-empty" role="status">正在加载主机库…</div>
      <div v-else-if="loadState === 'failed'" class="conn-empty" role="alert">
        <b>无法读取本机主机库</b><span>请在桌面应用中重试</span>
        <button class="ghost-btn" type="button" @click="emit('retry')">重新加载</button>
      </div>
      <div v-else-if="!rows.length" class="conn-empty">
        <b>没有匹配的主机</b><span>换个关键词或分组试试</span>
      </div>
    </div>
    <div class="file-statusbar">
      <span>单击查看详情，双击{{ fixture ? '打开终端' : '核验指纹' }}</span
      ><span class="status-right">↑ ↓ 选择　Enter {{ fixture ? '连接' : '核验' }}</span>
    </div>
  </main>
</template>
