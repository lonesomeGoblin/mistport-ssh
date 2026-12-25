<script setup lang="ts">
import { computed, nextTick, onUnmounted, shallowRef, useTemplateRef, watchEffect } from 'vue'
import { createRemoteDrafts } from '../features/files/remoteFiles'
import DownloadQueue from '../features/transfers/DownloadQueue.vue'
import { useLiveQueue } from '../features/transfers/liveQueue'
import LoginDialog from '../features/trust/LoginDialog.vue'
import { matchesRoute, useLiveSessions, type Address } from '../domain/liveSessions'
import type { Host } from '../domain/types'
import VerifyHost from '../features/trust/VerifyHost.vue'
import type { Gateway } from '../gateways/desktop'
import { useProfiles } from '../features/directory/useProfiles'
import { useTerminalRegistry } from '../domain/terminals'
import Directory from '../features/directory/Directory.vue'
import Workbench from '../features/workbench/Workbench.vue'
import Assistant from '../features/assistant/Assistant.vue'
import Appearance from '../features/appearance/Appearance.vue'
import ExitReview from './ExitReview.vue'
import TitleBar from './TitleBar.vue'
import StatusBar from './StatusBar.vue'
import OverlayHost from './OverlayHost.vue'
const { gateway } = defineProps<{ gateway: Gateway }>()
const { fixture } = gateway
const directory = useTemplateRef('directory')
const desk = useTemplateRef('desk')
const sample = fixture ? useTerminalRegistry(gateway) : undefined
const live = useLiveSessions(async (id, bytes) => {
  await nextTick()
  if (!desk.value) throw new Error('终端视图已关闭')
  await desk.value.write(id, bytes)
}, toast)
const registry = sample ?? live
const { tabs, active, liveIds } = registry
const onlineTerminals = computed(
  () => new Set(tabs.value.filter((t) => !t.stopped).map((t) => t.id)),
)
const title = useTemplateRef('title')
const overlay = useTemplateRef('overlay')
const { hosts: profiles, state, retry, save, markUsed, trackLogin } = useProfiles(gateway, toast)
const hosts = computed(() => (fixture ? profiles.value : profiles.value.map(live.visibleHost)))
const query = shallowRef('')
const home = shallowRef(true)
const modal = shallowRef(false)
const settings = shallowRef(false)
const queue = shallowRef(false)
const pending = shallowRef(0)
const drafts = createRemoteDrafts()
const transfers = useLiveQueue(
  () => tabs.value,
  toast,
  () => {
    if (unlocked.value && !home.value) queue.value = true
  },
  (sessionId, path) => desk.value?.uploaded(sessionId, path),
)
const aiHidden = shallowRef(innerWidth < 950)
const theme = shallowRef('冷夜极光')
const folder = shallowRef<string>()
type Route = { host: Host; jump?: Host }
const verifying = shallowRef<Route>()
const login = shallowRef<Route>()
const unlocked = computed(() => !modal.value && !settings.value && !verifying.value && !login.value)
function verified() {
  login.value = verifying.value
  verifying.value = undefined
}
function connected(address: Address) {
  const route = login.value
  login.value = undefined
  if (!route) return
  const { host, jump } = route
  try {
    live.enter(host, address, trackLogin(host, jump), jump)
    home.value = false
  } catch {
    toast('无法接管终端，请重新连接')
  }
}
function command(id: string, text: string, action: 'insert' | 'execute') {
  const tab = active.value
  if (
    fixture ||
    home.value ||
    !unlocked.value ||
    aiHidden.value ||
    !tab ||
    tab.id !== id ||
    tab.stopped
  )
    return
  if (innerWidth < 950) aiHidden.value = true
  void desk.value?.propose(id, text, action)
}
function finishVerification(message?: string) {
  verifying.value = undefined
  if (message) toast(message)
}
watchEffect(() => {
  document.body.classList.toggle('at-home', home.value)
  document.body.classList.toggle('has-live', liveIds.value.length > 0)
})
function toast(message: string) {
  overlay.value?.notify(message)
}
function goHome() {
  sample?.cancel()
  queue.value = false
  settings.value = false
  home.value = true
}
function disconnect(id: string) {
  const selected = active.value?.host.id === id
  registry.disconnect(id)
  queue.value = false
  if (!liveIds.value.length) goHome()
  else if (selected) desk.value?.resetView()
}
function close(id: string) {
  const error = registry.close(id)
  if (error) toast(error)
  if (!active.value) goHome()
}
function openSettings() {
  queue.value = false
  settings.value = true
}
function reconnect() {
  const tab = active.value
  if (sample || home.value || !unlocked.value || !tab?.stopped) return
  const action = live.recovery.value
  if (!action) return
  if (action.kind === 'resume') return live.activate(action.id)
  const host = profiles.value.find((item) => item.id === tab.host.id)
  const jump = host?.jump ? profiles.value.find((item) => item.id === host.jump) : undefined
  goHome()
  if (action.kind === 'review' || !matchesRoute(tab, host, jump))
    return toast('连接路径或账号已变更，请在连接中心重新核对')
  void enter(tab.host.id)
}
async function enter(id: string) {
  const host = hosts.value.find((h) => h.id === id)
  if (!host || verifying.value || login.value) return
  if (!sample) {
    if (live.resume(host.id)) {
      home.value = false
      return
    }
    if (state.value !== 'ready') return toast('请等待主机库加载完成')
    const jump = profiles.value.find((profile) => profile.id === host.jump)
    if (host.jump && (!jump || jump.jump || jump.id === host.id))
      return toast('跳板配置不可用，请核对连接路径')
    verifying.value = jump ? { host, jump } : { host }
    return
  }
  try {
    if (!(await sample.enter(host))) return
    markUsed(id)
    home.value = false
  } catch {
    toast('无法打开终端，请检查连接配置和服务状态')
  }
}
function saved(id: string, connect: boolean) {
  query.value = ''
  if (connect) void enter(id)
}
async function search(event: KeyboardEvent) {
  if (
    event.isComposing ||
    event.defaultPrevented ||
    !(event.ctrlKey || event.metaKey) ||
    event.key.toLowerCase() !== 'k'
  )
    return
  event.preventDefault()
  if (
    !unlocked.value ||
    document.querySelector('dialog[open], [aria-modal="true"]:not([aria-hidden="true"])')
  )
    return
  if (!home.value) {
    goHome()
    query.value = ''
    directory.value?.reset()
    await nextTick()
  }
  title.value?.focusSearch()
}
window.addEventListener('keydown', search)
onUnmounted(() => {
  window.removeEventListener('keydown', search)
  sample?.cancel()
})
</script>
<template>
  <div class="wallpaper"></div>
  <div class="bg-photo" id="bgPhoto" aria-hidden="true"></div>
  <div class="scrim"></div>
  <div class="grain"></div>
  <div class="frame">
    <TitleBar
      ref="title"
      v-model:query="query"
      :home
      :has-tabs="tabs.length > 0"
      :stopped="active?.stopped"
      @resume="home = false"
      :pending="fixture ? pending : transfers.pending.value"
      :ai-hidden="aiHidden"
      :queued="queue"
      @home="goHome"
      @create="directory?.create()"
      @theme="openSettings"
      @toggle="aiHidden = !aiHidden"
      @queue="queue = !queue"
      @disconnect="active && disconnect(active.host.id)"
    />
    <Workbench
      v-if="active"
      ref="desk"
      :tabs
      :drafts
      @transfer="transfers.enqueue"
      :recovery="live.recovery.value?.kind"
      :active
      :fixture
      :visible="!home"
      :ai-hidden="aiHidden"
      :queue-open="queue"
      :download-directory="folder"
      @close="close"
      @activate="registry.activate"
      @ready="live.ready"
      @input="live.input"
      @resize="live.resize"
      @add="registry.add"
      @reconnect="reconnect"
      @toast="toast"
      @queue="queue = $event"
      @pending="pending = $event"
    >
      <Assistant
        :terminal-name="active.label"
        :terminal-id="active.id"
        :online-terminals="onlineTerminals"
        :host="active.host.user + '@' + active.host.host + ':' + active.host.port"
        @command="command"
        :user="active.host.user"
        :visible="!home && !aiHidden"
        :fixture
        @notify="toast"
      />
    </Workbench>
    <Directory
      ref="directory"
      :hosts
      :live-ids="liveIds"
      :jump-names="live.jumpNames.value"
      :query
      :visible="home && unlocked"
      :fixture
      @enter="enter"
      @disconnect="disconnect"
      :load-state="state"
      :persist="save"
      @retry="retry"
      @saved="saved"
      @settings="openSettings"
      @modal="modal = $event"
      @toast="toast"
    />
    <StatusBar
      :home
      :via-jump="!!active?.jumpSnapshot"
      :stopped="active?.stopped"
      :count="tabs.length"
      :connections="liveIds.length"
      :theme
    />
  </div>
  <DownloadQueue
    v-if="!fixture"
    live
    :open="queue && unlocked && !home"
    :tasks="transfers.tasks.value"
    :pending="transfers.pending.value"
    :host="active?.host.name ?? '本地工作区'"
    @close="queue = false"
    @toggle="transfers.toggle"
    @remove="transfers.remove"
    @abandon="transfers.abandon"
    @clear="transfers.clear"
  />
  <ExitReview
    v-if="!fixture"
    :dirty="drafts.dirty"
    :pending="transfers.pending.value"
    @notify="toast"
  />
  <Appearance
    :open="settings"
    :fixture
    @close="settings = false"
    @theme="theme = $event"
    @notify="toast"
    @directory="folder = $event"
  />
  <VerifyHost
    v-if="verifying && gateway.verify"
    v-bind="verifying"
    :verify="gateway.verify"
    @finish="finishVerification"
    @verified="verified"
  />
  <LoginDialog
    v-if="login"
    v-bind="login"
    @close="login = undefined"
    @connected="connected"
    @toast="toast"
  />
  <OverlayHost ref="overlay" />
</template>
