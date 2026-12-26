<script setup lang="ts">
import {
  computed,
  defineAsyncComponent,
  nextTick,
  onBeforeUnmount,
  onMounted,
  shallowRef,
  useTemplateRef,
  watch,
} from 'vue'
import type { Recovery } from '../../domain/liveSessions'
import type { Terminal } from '../../domain/types'
import MpTabs from '../../ui/MpTabs.vue'
import type { RemoteDrafts } from '../files/remoteFiles'
import { useRemoteTree } from '../files/remoteTree'
import type { TransferRequest } from '../transfers/liveQueue'
import RemoteFiles from '../files/RemoteFiles.vue'
import LiveMonitor from '../monitor/LiveMonitor.vue'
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
import CommandReview from './CommandReview.vue'
import TerminalStrip from './TerminalStrip.vue'
import TerminalSurface from './TerminalSurface.vue'
const LiveTerminal = defineAsyncComponent(() => import('./LiveTerminal.vue'))
import { fixtureTerminal } from './fixtureTerminal'

const { drafts, tabs, active, recovery, visible, aiHidden, queueOpen, fixture, downloadDirectory } =
  defineProps<{
    drafts: RemoteDrafts
    tabs: Terminal[]
    active: Terminal
    recovery?: Recovery['kind']
    visible: boolean
    aiHidden: boolean
    queueOpen: boolean
    fixture: boolean
    downloadDirectory?: string
  }>()
const emit = defineEmits<{
  transfer: [request: TransferRequest]
  add: []
  reconnect: []
  close: [id: string]
  activate: [id: string]
  toast: [message: string]
  queue: [open: boolean]
  pending: [count: number]
  ready: [id: string]
  input: [id: string, bytes: Uint8Array]
  resize: [id: string, cols: number, rows: number]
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
const demo = import.meta.env.MODE === 'fixture' && fixture
const { dimensions, change } = useColumns(workspace, () => aiHidden, notify)
const {
  sessions,
  record,
  branch,
  treeFiles,
  metadata: treeMetadata,
  toggle: toggleBranch,
} = useRemoteTree(
  () => tabs,
  () => active,
  drafts,
  notify,
)
const remotePanels = useTemplateRef<InstanceType<typeof RemoteFiles>[]>('remotePanels')
const showFiles = computed(() => !demo && visible && view.value === 'files' && !active.stopped)
function remotePanel() {
  return remotePanels.value?.find((panel) => panel.sessionId === active.sessionId)
}
function navigateRemote(path: string) {
  if (showFiles.value) remotePanel()?.open(path)
}
function treeContext(event: MouseEvent, path?: string) {
  if (!showFiles.value) return
  if (!path) return remotePanel()?.context(event)
  const row = treeFiles.value.get(path)
  if (!row) return
  const item = treeMetadata.value.get(path)
  const kind = row.saved === null ? 'directory' : 'file'
  remotePanel()?.context(event, path, {
    kind,
    revision: item?.kind === kind ? item.revision : null,
  })
}
function uploaded(id: string, path: string) {
  if (showFiles.value && id === active.sessionId && branch.value?.path === parentPath(path))
    remotePanel()?.refresh()
}
const recoveryActions = {
  resume: { label: '切回在线终端', hint: '切换到此主机的在线终端' },
  reconnect: { label: '重新连接', hint: '重新核验并登录，旧终端保持只读，不重放输入' },
  review: { label: '核对配置', hint: '在线会话与原连接不同，请在连接中心核对' },
}
const stripTabs = computed(() =>
  tabs.map((tab) => (tab.stopped ? { ...tab, label: '已退出 · ' + tab.label } : tab)),
)
const panes = useTemplateRef<InstanceType<typeof LiveTerminal>[]>('panes')
function terminal(id: string) {
  // Vue does not guarantee that v-for refs follow the current tab order.
  const pane = panes.value?.find((item) => item.$props.terminalId === id)
  if (!pane || !tabs.some((tab) => tab.id === id)) throw new Error('终端已关闭')
  return pane
}
async function write(id: string, bytes: Uint8Array) {
  await terminal(id).write(bytes)
}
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
      if (demo) await navigator.clipboard.writeText(runs.value.map(([, text]) => text).join(''))
      else await terminal(active.id).copy()
      notify('已复制终端内容')
    } catch {
      notify('复制失败')
    }
  } else if (action === 'remove') {
    if (demo) cleared.value = new Set([...cleared.value, active.id])
    else terminal(active.id).clear()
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
const review = useTemplateRef('commandReview')
async function propose(id: string, text: string, action: 'insert' | 'execute') {
  if (demo || !visible || active.id !== id || !active.sessionId || active.stopped) return
  resetView()
  await nextTick()
  if (visible && active.id === id && !active.stopped) await review.value?.stage(id, text, action)
}
defineExpose({ resetView, write, uploaded, propose })
watch(
  () => active.stopped,
  (stopped) => {
    if (stopped) resetView()
  },
)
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
    if (demo) document.getElementById('termSearchBtn')?.focus({ preventScroll: true })
    return
  }
  if (!event.ctrlKey && !event.metaKey) return
  const key = event.key.toLowerCase()
  if (demo && key === 's' && view.value === 'files' && files.value.selected.saved !== null) {
    event.preventDefault()
    save()
  }
  if (
    key === 'f' &&
    (!(event.target instanceof HTMLTextAreaElement) ||
      event.target.classList.contains('xterm-helper-textarea'))
  ) {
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
    :class="{ 'ai-collapsed': aiHidden, 'live-workspace': !demo, 'live-files': showFiles }"
    :inert="!visible"
    :style="{
      '--tree-width': dimensions.treeWidth + 'px',
      '--ai-width': dimensions.aiWidth + 'px',
    }"
  >
    <SplitHandle
      v-if="demo || showFiles"
      side="tree"
      :min="188"
      :max="dimensions.treeMax"
      :width="dimensions.treeWidth"
      @resize="change('tree', $event)"
      @reset="change('tree', 0)"
    />
    <aside v-if="demo || showFiles" class="sidebar glass-panel">
      <aside class="tree-panel" aria-label="远程文件树">
        <div class="tree-head">
          <span class="tree-head-title">远程文件</span
          ><span class="sftp-badge"><span class="dot"></span>SFTP</span>
        </div>
        <div
          class="file-tree"
          ref="tree"
          @contextmenu.prevent="demo ? context($event) : treeContext($event)"
        >
          <FileTree
            v-if="demo"
            path="/"
            :current="files.current"
            :files="files.entries"
            :expanded="files.expanded"
            :target="fileMenu?.path"
            @toggle="files.toggle($event)"
            @open="navigate"
            @menu="context"
          />
          <FileTree
            v-else-if="branch"
            path="/"
            :files="treeFiles"
            :current="branch.path"
            :expanded="branch.expanded"
            :target="remotePanel()?.target"
            :listing-path="remotePanel()?.listingPath"
            @toggle="toggleBranch($event, (path) => remotePanel()?.listBranch(path))"
            @menu="treeContext"
            @open="navigateRemote"
          />
        </div>
      </aside>
    </aside>
    <main class="main glass-panel">
      <TerminalStrip
        :tabs="stripTabs"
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
          <span v-if="!active.stopped" class="live-dot"></span
          ><span class="hostbar-host">{{ active.host.user }}@{{ active.host.host }}</span>
          <span class="meta-chip accent">{{ active.host.group }}</span><span
            v-if="system"
            class="meta-chip"
            >{{ system.name }}</span
          >
        </div>
        <div v-if="demo || !active.stopped" class="hostbar-right">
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
        <div v-else-if="active.stopped && recovery" class="exit-state">
          <span role="status">{{
            active.exitCode === undefined ? '连接已断开' : '已退出 · 退出码 ' + active.exitCode
          }}</span>
          <button
            type="button"
            class="ghost-btn"
            :data-tooltip="recoveryActions[recovery].hint"
            @click="emit('reconnect')"
          >
            {{ recoveryActions[recovery].label }}
          </button>
        </div>
      </div>
      <div class="views">
        <TerminalSurface
          v-if="demo"
          :key="active.id"
          :runs
          :searching
          :class="{ active: view === 'terminal' }"
          @dismiss="searching = false"
        />
        <template v-else>
          <LiveTerminal
            v-for="tab in tabs"
            :key="tab.id"
            ref="panes"
            :terminal-id="tab.id"
            :visible="visible && view === 'terminal' && tab.id === active.id"
            :searching="searching && tab.id === active.id"
            :stopped="!!tab.stopped"
            @ready="!tab.stopped && emit('ready', tab.id)"
            @input="
              !tab.stopped &&
              visible &&
              view === 'terminal' &&
              tab.id === active.id &&
              emit('input', tab.id, $event)
            "
            @resize="(cols, rows) => !tab.stopped && emit('resize', tab.id, cols, rows)"
            @dismiss="tab.id === active.id && (searching = false)"
            @toast="notify"
          />
          <RemoteFiles
            v-for="session in sessions"
            :key="session.sessionId"
            ref="remotePanels"
            :session-id="session.sessionId"
            :workspace-id="session.workspace"
            :drafts
            :visible="showFiles && active.sessionId === session.sessionId"
            @navigated="record(session.sessionId, $event)"
            @upload="emit('transfer', { tab: session.tab, direction: 'upload', path: $event })"
            @download="emit('transfer', { tab: session.tab, direction: 'download', path: $event })"
          />
          <LiveMonitor
            v-if="visible && view === 'monitor' && active.sessionId && !active.stopped"
            :key="active.sessionId"
            :session-id="active.sessionId"
            :host="active.host.name"
          />
        </template>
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
      <CommandReview
        v-if="!demo"
        ref="commandReview"
        :active
        :visible="visible && view === 'terminal'"
        @notify="notify"
        @execute="
          (id, bytes) =>
            visible &&
            view === 'terminal' &&
            active.id === id &&
            !active.stopped &&
            emit('input', id, bytes)
        "
      />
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
      v-if="demo"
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

<style scoped>
#deskWorkspace.live-workspace {
  grid-template-columns: minmax(0, 1fr);
  padding-inline: 10px;
}
@media (min-width: 861px) {
  #deskWorkspace.live-files {
    grid-template-columns: var(--tree-width) minmax(0, 1fr);
  }
}
@media (min-width: 950px) {
  /* Keep the same tracks while the assistant shrinks to zero. */
  #deskWorkspace.live-workspace {
    grid-template-columns: minmax(0, 1fr) var(--desk-ai);
  }
  #deskWorkspace.live-files {
    grid-template-columns: var(--tree-width) minmax(0, 1fr) var(--desk-ai);
  }
  #deskWorkspace.live-workspace.ai-collapsed {
    padding-right: 0;
  }
  #deskWorkspace.live-workspace.ai-collapsed :deep(.ai-panel) {
    border-inline-width: 0;
  }
}
@media (max-width: 860px) {
  #deskWorkspace.live-files :is(.sidebar, .split-handle) {
    display: none;
  }
}
.exit-state button {
  color: var(--accent);
  font-size: 12px;
  border: 1px solid var(--glass-border);
  padding-inline: 9px;
}
.exit-state {
  display: flex;
  align-items: center;
  gap: 8px;
  flex: none;
  color: var(--amber);
  white-space: nowrap;
}
</style>
