<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, shallowRef, useTemplateRef, watch } from 'vue'
import type { Terminal } from '../../domain/types'
import MpTabs from '../../ui/MpTabs.vue'
import FileTree from '../files/FileTree.vue'
import FilePanel from '../files/FilePanel.vue'
import FileDialog from '../files/FileDialog.vue'
import { parentPath } from '../files/workspace'
import { useFileWorkspace } from '../files/useFileWorkspace'
import ResourceGrid from '../monitor/ResourceGrid.vue'
import { fixtureMetrics } from '../monitor/fixtureMetrics'
import DownloadQueue from '../transfers/DownloadQueue.vue'
import { fixtureQueue, useTransfers } from '../transfers/queue'
import { useColumns } from './layout'
import SplitHandle from './SplitHandle.vue'
import ContextMenu from './ContextMenu.vue'
import TerminalStrip from './TerminalStrip.vue'
import TerminalSurface from './TerminalSurface.vue'
import { fixtureTerminal } from './fixtureTerminal'

const { tabs, active, visible, aiHidden, queueOpen, fixture, downloadDirectory } = defineProps<{
  tabs: Terminal[]
  active: Terminal
  visible: boolean
  aiHidden: boolean
  queueOpen: boolean
  fixture: boolean
  downloadDirectory?: string
}>()
const emit = defineEmits<{
  add: []
  close: [id: string]
  activate: [id: string]
  toast: [message: string]
  queue: [open: boolean]
  pending: [count: number]
}>()
const views = [
  { value: 'terminal', label: '终端' },
  { value: 'files', label: '文件' },
  { value: 'monitor', label: '监控' },
]
const view = shallowRef('terminal')
const workspace = useTemplateRef<HTMLElement>('workspace')
const tree = useTemplateRef<HTMLElement>('tree')
const notify = (message: string) => emit('toast', message)
const { dimensions, change } = useColumns(workspace, () => aiHidden, notify)
const demo = import.meta.env.MODE === 'fixture' && fixture
const system = demo ? { name: 'Ubuntu 24.04', latency: '18 ms' } : null
const { tasks, pending, enqueue, toggle, remove, clear, pauseHost } = useTransfers(
  demo ? fixtureQueue() : [],
)
watch(pending, (count) => emit('pending', count), { immediate: true })
const { files, navigate, save, context, fileMenu, action, operation, confirm, chooseFile } =
  useFileWorkspace({
    active: () => active.host,
    fixture: demo,
    tree,
    notify,
    showFiles: () => {
      view.value = 'files'
    },
    download: (target) => {
      const added = enqueue(target)
      emit('queue', true)
      notify(added ? '已加入下载队列：' + target.name : '该文件已在下载队列中')
    },
  })
const metrics = shallowRef(demo ? fixtureMetrics() : null)
function refresh() {
  if (import.meta.env.MODE === 'fixture' && demo) {
    metrics.value = fixtureMetrics()
    notify('已重新读取模拟采样')
  }
}

const cleared = shallowRef(new Set<string>())
const runs = computed(() => (!demo || cleared.value.has(active.id) ? [] : fixtureTerminal(active)))
const searching = shallowRef(false)
const sessionMenu = shallowRef<{ x: number; y: number; anchor: HTMLElement }>()
const tools = [
  { action: 'search', label: '搜索终端' },
  { action: 'copy', label: '复制终端内容' },
  { action: 'remove', label: '清空终端', danger: true },
]
function more(event: MouseEvent) {
  if (sessionMenu.value) {
    sessionMenu.value = undefined
    return
  }
  const anchor = event.currentTarget
  if (!(anchor instanceof HTMLElement)) return
  const rect = anchor.getBoundingClientRect()
  sessionMenu.value = { anchor, x: rect.right, y: rect.bottom + 6 }
}
function search() {
  view.value = 'terminal'
  searching.value = true
}
async function tool(action: string) {
  sessionMenu.value = undefined
  if (action === 'search') search()
  else if (action === 'copy') {
    try {
      await navigator.clipboard.writeText(runs.value.map(([, text]) => text).join(''))
      notify('已复制终端内容')
    } catch {
      notify('复制失败')
    }
  } else if (action === 'remove') {
    cleared.value = new Set([...cleared.value, active.id])
    searching.value = false
  }
}
function dismiss() {
  sessionMenu.value = undefined
  fileMenu.value = undefined
  searching.value = false
  operation.value = undefined
}
function resetView() {
  dismiss()
  view.value = 'terminal'
}
defineExpose({ resetView })
watch(
  () => visible,
  () => {
    dismiss()
    view.value = 'terminal'
    if (!visible && queueOpen) emit('queue', false)
  },
)
watch(() => active.id, dismiss)
watch(view, () => {
  if (view.value !== 'terminal') searching.value = false
})
watch(
  () => tabs.map((tab) => ({ id: tab.id, host: tab.host.id })),
  (next, before) => {
    for (const item of before) {
      if (next.some((tab) => tab.host === item.host)) continue
      pauseHost(item.host)
    }
    const ids = new Set(next.map((tab) => tab.id))
    cleared.value = new Set([...cleared.value].filter((id) => ids.has(id)))
  },
)
function shortcut(event: KeyboardEvent) {
  if (
    !visible ||
    event.defaultPrevented ||
    event.isComposing ||
    operation.value ||
    queueOpen ||
    document.querySelector(
      '.modal.open,#themeDrawer.open,[role="dialog"]:not([aria-hidden=true]),dialog[open]',
    )
  )
    return
  if (event.key === 'Escape' && !fileMenu.value && !sessionMenu.value && searching.value) {
    event.preventDefault()
    searching.value = false
    document.getElementById('termSearchBtn')?.focus({ preventScroll: true })
    return
  }
  if (!event.ctrlKey && !event.metaKey) return
  const key = event.key.toLowerCase()
  if (key === 's' && view.value === 'files' && files.value.selected.saved !== null) {
    event.preventDefault()
    save()
  }
  if (key === 'f' && !(event.target instanceof HTMLTextAreaElement)) {
    event.preventDefault()
    search()
  }
}
onMounted(() => window.addEventListener('keydown', shortcut))
onBeforeUnmount(() => window.removeEventListener('keydown', shortcut))
</script>
<template>
  <div
    class="workspace"
    id="deskWorkspace"
    ref="workspace"
    :class="{ 'ai-collapsed': aiHidden }"
    :inert="!visible"
    :style="{
      '--tree-width': dimensions.treeWidth + 'px',
      '--ai-width': dimensions.aiWidth + 'px',
    }"
  >
    <SplitHandle
      side="tree"
      :min="188"
      :max="dimensions.treeMax"
      :width="dimensions.treeWidth"
      @resize="change('tree', $event)"
      @reset="change('tree', 0)"
    />
    <aside class="sidebar glass-panel">
      <aside class="tree-panel" aria-label="远程文件树">
        <div class="tree-head">
          <span class="tree-head-title">远程文件</span
          ><span class="sftp-badge"><span class="dot"></span>SFTP</span>
        </div>
        <div class="file-tree" ref="tree" @contextmenu.prevent="context($event)">
          <FileTree
            path="/"
            :current="files.current"
            :files="files.entries"
            :expanded="files.expanded"
            :target="fileMenu?.path"
            @toggle="files.toggle($event)"
            @open="navigate"
            @menu="context"
          />
        </div>
      </aside>
    </aside>
    <main class="main glass-panel">
      <TerminalStrip
        :tabs
        :active-id="active.id"
        :visible
        :searching
        :menu-open="!!sessionMenu"
        @activate="emit('activate', $event)"
        @close="emit('close', $event)"
        @add="emit('add')"
        @search="searching ? (searching = false) : search()"
        @menu="more"
      />
      <div class="hostbar">
        <div class="hostbar-left">
          <span class="live-dot"></span
          ><span class="hostbar-host">{{ active.host.user }}@{{ active.host.host }}</span>
          <span class="meta-chip accent">{{ active.host.group }}</span><span
            v-if="system"
            class="meta-chip"
            >{{ system.name }}</span
          >
        </div>
        <div class="hostbar-right">
          <MpTabs
            v-model="view"
            :options="views"
            class="view-tabs view-switch"
            id="viewTabs"
            aria-label="主机视图"
          >
            <template #icon="{ value }">
              <svg
                class="ic"
                width="13"
                height="13"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="1.7"
                stroke-linecap="round"
                stroke-linejoin="round"
              >
                <template v-if="value === 'terminal'">
                  <rect x="3.5" y="4.5" width="17" height="15" rx="2.5" />
                  <path d="m7 9 3 3-3 3M12.5 15H17" />
                </template>
                <path
                  v-else-if="value === 'files'"
                  d="M3.5 7.5A2.5 2.5 0 0 1 6 5h3.6l2 2.2H18a2.5 2.5 0 0 1 2.5 2.5v6.8A2.5 2.5 0 0 1 18 19H6a2.5 2.5 0 0 1-2.5-2.5Z"
                />
                <path v-else d="M3 12h4l2.5-7 4.5 14 2.5-7H21" />
              </svg>
            </template>
          </MpTabs>
          <span class="hostbar-latency" v-if="system">{{ system.latency }}</span>
        </div>
      </div>
      <div class="views">
        <TerminalSurface
          :key="active.id"
          :runs
          :searching
          :class="{ active: view === 'terminal' }"
          @dismiss="searching = false"
        />
        <FilePanel
          v-if="demo"
          :key="active.host.id"
          :class="{ active: view === 'files' }"
          :files="files.entries"
          :current="files.selected"
          :target="fileMenu?.path"
          @open="navigate"
          @up="navigate(parentPath(files.current))"
          @menu="context"
          @edit="files.edit($event)"
          @save="save"
          @revert="files.revert()"
        />
        <ResourceGrid
          v-if="metrics"
          :host="active.host.name"
          :class="{ active: view === 'monitor' }"
          :sample="metrics"
          @refresh="refresh"
        />
      </div>
    </main>
    <SplitHandle
      side="ai"
      :min="240"
      :max="dimensions.aiMax"
      :width="dimensions.aiWidth"
      @resize="change('ai', $event)"
      @reset="change('ai', 0)"
    />
    <slot />
    <DownloadQueue
      :open="queueOpen && visible"
      :tasks
      :pending
      :host="active.host.name"
      :directory="downloadDirectory"
      @close="emit('queue', false)"
      @toggle="toggle"
      @remove="remove"
      @clear="clear"
    />
    <ContextMenu
      v-if="sessionMenu"
      v-bind="sessionMenu"
      :name="active.label"
      kind="终端"
      :items="tools"
      @dismiss="sessionMenu = undefined"
      @select="tool"
    />
    <ContextMenu
      v-else-if="fileMenu"
      v-bind="fileMenu"
      @dismiss="fileMenu = undefined"
      @select="action"
    />
    <FileDialog
      v-if="operation"
      :kind="operation.kind"
      :path="operation.kind === 'create' ? operation.parent : operation.path"
      @cancel="operation = undefined"
      @confirm="confirm"
    />
    <input v-if="demo" type="file" hidden ref="input" @change="chooseFile" />
  </div>
</template>
