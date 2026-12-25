<script setup lang="ts">
import { computed, shallowRef, watch } from 'vue'
import type { RemoteEntry, RemotePage } from '../../gateways/sftp'
import ContextMenu from '../workbench/ContextMenu.vue'
import FilePanel from './FilePanel.vue'
import FileDialog from './FileDialog.vue'
import RemoteDraftDialog from './RemoteDraftDialog.vue'
import { fileName, parentPath, type Entry } from './workspace'
import { childPath, fileEntries, useRemoteFiles, type RemoteDrafts } from './remoteFiles'

const props = defineProps<{
  sessionId: string
  workspaceId: string
  visible: boolean
  drafts: RemoteDrafts
}>()
const emit = defineEmits<{
  upload: [directory: string]
  download: [path: string]
  navigated: [page: RemotePage]
}>()
const {
  page,
  path,
  draft,
  draftPaths,
  saved,
  writing,
  loading,
  error,
  conflict,
  listingPath,
  listBranch,
  edit,
  revert,
  save,
  open,
  change,
} = useRemoteFiles(props, (result) => emit('navigated', result))
function refresh() {
  return open(path.value)
}

const metadata = computed(() => {
  const rows = new Map<string, RemoteEntry>()
  if (page.value?.kind === 'directory') {
    for (const item of page.value.entries) rows.set(childPath(page.value.path, item.name), item)
  }
  return rows
})
const files = computed(() => fileEntries(metadata.value, new Set(draftPaths.value)))
const current = computed<Entry | undefined>(() => {
  const result = page.value
  if (!result) return
  return {
    path: result.path,
    name: fileName(result.path),
    saved: result.kind === 'text' ? result.text : null,
    draft: result.kind === 'text' ? draft.value?.text : undefined,
    modified: saved.value ? '已保存' : undefined,
  }
})

type Operation =
  | { kind: 'mkdir' | 'create' | 'discard'; path: string }
  | { kind: 'rename' | 'remove'; path: string; revision: string }
type MenuItem = { label: string; action: string; danger?: boolean; separator?: boolean }
const operation = shallowRef<Operation>()
const review = shallowRef(false)
const notice = shallowRef('')
type MenuEntry = Pick<RemoteEntry, 'kind' | 'revision'>
const menu = shallowRef<{
  path?: string
  item?: MenuEntry
  directory: string
  ui: {
    name: string
    kind: string
    anchor: HTMLElement
    x: number
    y: number
    items: MenuItem[]
  }
}>()
defineExpose({
  sessionId: computed(() => props.sessionId),
  open,
  refresh,
  listBranch,
  listingPath,
  context,
  target: computed(() => menu.value?.path),
})
watch([page, () => props.visible, () => props.sessionId, () => props.workspaceId], () => {
  menu.value = undefined
  operation.value = undefined
  review.value = false
  notice.value = ''
})

function context(event: MouseEvent, target?: string, treeItem?: MenuEntry) {
  const anchor = event.currentTarget
  const currentPage = page.value
  if (!(anchor instanceof HTMLElement) || !currentPage || !props.visible || writing.value) return
  const item = treeItem ?? (target ? metadata.value.get(target) : undefined)
  if (target && !item) return
  const folder = item?.kind === 'directory'
  const items: MenuItem[] = []
  if (item) {
    if (item.kind === 'file') items.push({ action: 'download', label: '下载' })
    if (item.revision) items.push({ action: 'rename', label: '重命名' })
    items.push({ action: 'copy', label: '复制路径' })
    if (item.revision) items.push({ action: 'remove', label: '删除', danger: true })
  }
  items.push(
    { action: 'create', label: '新建目录', separator: !!item },
    { action: 'upload', label: folder ? '上传到此目录' : '上传文件' },
    { action: 'refresh', label: '刷新', separator: true },
  )
  const rect = anchor.getBoundingClientRect()
  menu.value = {
    path: target,
    item,
    directory: target
      ? folder
        ? target
        : parentPath(target)
      : currentPage.kind === 'directory'
        ? currentPage.path
        : parentPath(currentPage.path),
    ui: {
      name: target ?? '当前目录',
      kind: !item ? '目录' : folder ? '文件夹' : item.kind === 'other' ? '特殊文件' : '文件',
      anchor,
      items,
      x: event.clientX || rect.left,
      y: event.clientY || rect.bottom,
    },
  }
}
async function action(key: string) {
  const target = menu.value
  menu.value = undefined
  const result = page.value
  if (!target || !props.visible || writing.value || !result) return
  target.ui.anchor.focus({ preventScroll: true })
  const { item, directory } = target
  if (key === 'create') operation.value = { kind: 'mkdir', path: directory }
  if (key === 'upload') emit('upload', directory)
  if (key === 'refresh') void open(directory)
  if (!item || !target.path) return
  if (key === 'download' && item.kind === 'file') emit('download', target.path)
  if ((key === 'remove' || key === 'rename') && item.revision)
    operation.value = { kind: key, path: target.path, revision: item.revision }
  if (key === 'copy') {
    try {
      await navigator.clipboard.writeText(target.path)
      if (result === page.value) notice.value = '已复制路径'
    } catch {
      if (result === page.value) notice.value = '复制失败，请检查剪贴板权限。'
    }
  }
}
function confirm(name: string) {
  const op = operation.value
  operation.value = undefined
  if (!op || !props.visible || writing.value) return
  notice.value = ''
  if (op.kind === 'discard') {
    props.drafts.discard(props.workspaceId, op.path)
    if (op.path === path.value) void refresh()
    return
  }
  if (op.kind === 'remove') return change({ kind: 'remove', path: op.path, revision: op.revision })
  if (!name.trim() || name === '.' || name === '..' || /[\\/]/.test(name)) {
    error.value = '名称无效，请输入单个文件或目录名。'
    return
  }
  if (op.kind === 'rename')
    return change({ kind: 'rename', path: op.path, revision: op.revision, name })
  return change({ kind: op.kind, path: childPath(op.path, name) })
}
function reset() {
  if (conflict.value && path.value) operation.value = { kind: 'discard', path: path.value }
  else revert()
}
function discard(target: string) {
  review.value = false
  operation.value = { kind: 'discard', path: target }
}
</script>

<template>
  <template v-if="visible">
    <FilePanel
      v-if="page && current"
      class="active"
      :files
      :current
      :target="menu?.path"
      :remote="{ writing, blocked: conflict, metadata }"
      @open="open"
      @up="open(parentPath(current.path))"
      @menu="context"
      @edit="edit"
      @save="save"
      @revert="reset"
    >
      <template #tools>
        <div class="remote-tools">
          <button
            v-if="draftPaths.length"
            class="ghost-btn"
            :disabled="writing"
            @click="review = true"
          >
            草稿 ({{ draftPaths.length }})
          </button>
          <template v-if="page.kind === 'directory'">
            <button
              class="ghost-btn"
              :disabled="writing"
              @click="operation = { kind: 'create', path: page.path }"
            >
              新建文件
            </button>
            <button class="ghost-btn" :disabled="writing" @click="emit('upload', page.path)">
              上传
            </button>
            <button
              class="ghost-btn"
              :disabled="writing"
              aria-label="更多目录操作"
              aria-haspopup="menu"
              @click="context($event)"
            >
              更多
            </button>
          </template>
          <button v-else class="ghost-btn" :disabled="writing" @click="refresh">重新读取</button>
        </div>
      </template>
      <template #feedback>
        <p v-if="error || conflict" class="feedback" role="alert">
          {{ error || '远端内容已改变，无法直接覆盖。可在草稿中查看原文与当前版本。' }}
        </p>
        <p
          v-else-if="notice || (writing && page.kind === 'directory')"
          class="feedback"
          role="status"
        >
          {{ writing ? '正在更新远程目录…' : notice }}
        </p>
      </template>
    </FilePanel>
    <section
      v-else
      class="view active view-files"
      data-view-panel="files"
      id="panel-files"
      role="tabpanel"
      aria-label="文件"
    >
      <p v-if="loading" class="feedback" role="status">正在读取远端内容…</p>
      <template v-else>
        <p class="feedback" role="alert">{{ error }}</p>
        <div class="recovery">
          <button class="ghost-btn" @click="refresh">重试</button>
          <button v-if="path && path !== '/'" class="ghost-btn" @click="open(parentPath(path))">
            上一级目录
          </button>
          <button v-if="path" class="ghost-btn" @click="open(null)">主目录</button>
          <button v-if="draftPaths.length" class="ghost-btn" @click="review = true">
            查看草稿
          </button>
        </div>
      </template>
    </section>
    <ContextMenu v-if="menu" v-bind="menu.ui" @dismiss="menu = undefined" @select="action" />
    <FileDialog
      v-if="operation"
      :path="operation.path"
      :kind="operation.kind"
      remote
      @cancel="operation = undefined"
      @confirm="confirm"
    />
    <RemoteDraftDialog
      v-if="review"
      :drafts
      :workspace-id
      :path
      :page
      @close="review = false"
      @open="
        (target) => {
          review = false
          open(target)
        }
      "
      @discard="discard"
    />
  </template>
</template>

<style scoped>
.remote-tools,
.recovery {
  display: flex;
  align-items: center;
  gap: 5px;
}
.remote-tools {
  margin-left: auto;
  flex: none;
}
.remote-tools button,
.recovery button {
  font-size: 11px;
  padding-inline: 8px;
  white-space: nowrap;
}
.recovery {
  flex-wrap: wrap;
}
.feedback {
  color: var(--text-2);
  font-size: 12px;
  overflow-wrap: anywhere;
}
.feedback[role='alert'] {
  color: var(--amber);
}
@media (max-width: 650px) {
  .remote-tools button {
    padding-inline: 4px;
  }
}
</style>
