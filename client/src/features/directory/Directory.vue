<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, shallowRef, useTemplateRef, watch } from 'vue'
import type { Host } from '../../domain/types'
import type { LoadState } from './useProfiles'
import { all, emptyHost, favorites, filterHosts, inScope, scopes } from './hosts'
import ConnectionForm from './ConnectionForm.vue'
import HostDetails from './HostDetails.vue'
import HostRail from './HostRail.vue'
import HostTable from './HostTable.vue'

const props = defineProps<{
  hosts: Host[]
  loadState: LoadState
  persist: (input: Host) => Promise<Host | undefined>
  liveIds: string[]
  jumpNames: ReadonlyMap<string, string>
  query: string
  visible: boolean
  fixture: boolean
}>()
const emit = defineEmits<{
  enter: [id: string]
  disconnect: [id: string]
  saved: [id: string, connect: boolean]
  retry: []
  settings: []
  toast: [message: string]
  modal: [open: boolean]
}>()
const table = useTemplateRef('table')
const scope = shallowRef(all)
const recentFirst = shallowRef(true)
const pickedId = shallowRef<string>()
const detailsOpen = shallowRef(false)
const editing = shallowRef<Host>()
const saving = shallowRef(false)
const filters = computed(() =>
  scopes.map((name) => ({ name, count: inScope(props.hosts, name).length })),
)
const rows = computed(() =>
  filterHosts(inScope(props.hosts, scope.value), props.query, recentFirst.value),
)
const selected = computed(() => rows.value.find((host) => host.id === pickedId.value))
const jumpName = computed(
  () =>
    props.jumpNames.get(selected.value?.id ?? '') ??
    props.hosts.find((host) => host.id === selected.value?.jump)?.name ??
    '',
)
const live = computed(() => new Set(props.liveIds))
const connected = computed(() => props.hosts.filter((host) => live.value.has(host.id)))

function dismiss() {
  if (document.activeElement?.closest('#hostDetails')) table.value?.revealSelection(true)
  detailsOpen.value = false
}

watch(() => props.query, dismiss)
watch(
  rows,
  (list) => {
    if (!list.some((host) => host.id === pickedId.value)) {
      dismiss()
      pickedId.value = list[0]?.id
    }
  },
  { immediate: true },
)

function changeScope(name: string) {
  scope.value = name
  dismiss()
}

function reset() {
  changeScope(all)
}

function inspect(id: string) {
  pickedId.value = id
  detailsOpen.value = true
}

function enter(id: string) {
  pickedId.value = id
  dismiss()
  emit('enter', id)
}

async function toggleFavorite(id: string) {
  const host = props.hosts.find((item) => item.id === id)
  if (!host) return
  const removed = scope.value === favorites
  const updated = await props.persist({ ...host, favorite: !host.favorite })
  if (!updated || !removed || scope.value !== favorites || editing.value || !props.visible) return
  await nextTick()
  if (!table.value?.revealSelection(true)) document.getElementById('findHost')?.focus()
}

let opener: HTMLElement | undefined
function edit(host: Host) {
  if (editing.value) return
  opener = document.activeElement instanceof HTMLElement ? document.activeElement : undefined
  editing.value = { ...host }
  emit('modal', true)
}

function create() {
  edit(emptyHost())
}

function closeForm() {
  editing.value = undefined
  emit('modal', false)
  const target = opener
  opener = undefined
  void nextTick(() => target?.focus({ preventScroll: true }))
}

// Only the editor that submitted this draft may close or start a connection.
async function save(host: Host, connect: boolean) {
  const editor = editing.value
  if (!editor || saving.value) return
  saving.value = true
  try {
    const saved = await props.persist(host)
    if (!saved || editing.value !== editor) return
    scope.value = all
    pickedId.value = saved.id
    if (connect) dismiss()
    closeForm()
    emit('saved', saved.id, connect)
  } finally {
    saving.value = false
  }
}

async function onKey(event: KeyboardEvent) {
  if (!props.visible || editing.value || event.defaultPrevented || event.isComposing) return
  if (event.key === 'Escape' && detailsOpen.value) {
    event.preventDefault()
    dismiss()
    return
  }
  if (event.ctrlKey || event.altKey || event.metaKey || !rows.value.length) return
  const target = event.target
  if (
    !(target instanceof Element) ||
    target.closest('button,select,textarea,input:not(#findHost),[contenteditable]')
  )
    return
  const rowId = target.closest<HTMLElement>('[data-host]')?.dataset.host
  const current = rowId ?? pickedId.value
  if (event.key === ' ' && rowId) {
    event.preventDefault()
    inspect(rowId)
  } else if (event.key === 'Enter' && current) {
    event.preventDefault()
    if (!event.repeat) enter(current)
  } else if (event.key === 'ArrowUp' || event.key === 'ArrowDown') {
    event.preventDefault()
    const index = rows.value.findIndex((host) => host.id === current)
    const newIndex = index + (event.key === 'ArrowDown' ? 1 : -1)
    pickedId.value = rows.value[Math.min(rows.value.length - 1, Math.max(0, newIndex))].id
    await nextTick()
    table.value?.revealSelection(target.id !== 'findHost')
  }
}

onMounted(() => window.addEventListener('keydown', onKey))
onUnmounted(() => {
  window.removeEventListener('keydown', onKey)
  editing.value = undefined
})
defineExpose({ create, reset })
</script>

<template>
  <div class="workspace" id="directory" :class="{ peek: detailsOpen }" aria-label="连接中心">
    <HostRail
      :count="hosts.length"
      :filters="filters"
      :scope="scope"
      :connected="connected"
      @change-scope="changeScope"
      @enter="enter"
      @settings="emit('settings')"
    />
    <HostTable
      :fixture
      ref="table"
      :rows="rows"
      :load-state="loadState"
      @retry="emit('retry')"
      :picked-id="pickedId"
      :live="live"
      :details-open="detailsOpen"
      :recent-first="recentFirst"
      :scope="scope"
      @change-scope="changeScope"
      @sort="recentFirst = !recentFirst"
      @inspect="inspect"
      @enter="enter"
      @favorite="toggleFavorite"
    />
    <HostDetails
      :fixture
      :host="selected"
      :jump-name="jumpName"
      :open="detailsOpen"
      :connected="!!selected && live.has(selected.id)"
      @edit="edit"
      @dismiss="dismiss"
      @enter="enter"
      @disconnect="emit('disconnect', $event)"
      @favorite="toggleFavorite"
    />
    <ConnectionForm
      v-if="editing"
      :host="editing"
      :hosts="hosts"
      :fixture="fixture"
      :saving
      @cancel="!saving && closeForm()"
      @save="save"
      @toast="emit('toast', $event)"
    />
  </div>
</template>
