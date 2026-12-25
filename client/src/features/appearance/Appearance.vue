<script setup lang="ts">
import {
  computed,
  onMounted,
  onUnmounted,
  reactive,
  shallowRef,
  useTemplateRef,
  watch,
  watchEffect,
} from 'vue'
import MpTabs from '../../ui/MpTabs.vue'
import PhotoCrop from './PhotoCrop.vue'
import DownloadDirectory from './DownloadDirectory.vue'
import { accents, presets, renderTheme, restorePreferences, sliders } from './themes'

const props = defineProps<{ open: boolean; fixture: boolean }>()
const emit = defineEmits<{
  close: []
  theme: [name: string]
  notify: [message: string]
  directory: [name: string]
}>()
const tabs = [
  { value: 'appearance', label: '外观与主题' },
  { value: 'downloads', label: '下载目录' },
]
const tab = shallowRef('appearance')
const content = useTemplateRef<HTMLDivElement>('content')
const input = useTemplateRef<HTMLInputElement>('input')
const pending = shallowRef<File>()
const key = props.fixture ? 'mistport.fixture.appearance.v1' : 'mistport.appearance.v1'
function loadPreferences() {
  try {
    return restorePreferences(JSON.parse(sessionStorage.getItem(key) || 'null'))
  } catch {
    emit('notify', '无法读取外观设置，已载入预置主题')
    return restorePreferences(null)
  }
}
const state = reactive(loadPreferences())
const theme = computed(() => state.themes[state.active]!)
const custom = computed(() => !accents.some(([value]) => value === theme.value.accent))
const saved = shallowRef(true)
watchEffect(() => {
  renderTheme(theme.value, state.background)
  emit('theme', theme.value.name)
})
watch(state, () => {
  try {
    sessionStorage.setItem(key, JSON.stringify(state))
    saved.value = true
  } catch {
    saved.value = false
    emit('notify', '外观已应用，但无法保存到当前窗口')
  }
})
watch(
  () => props.open,
  (open) => {
    pending.value = undefined
    if (open) tab.value = 'appearance'
  },
)
watch(tab, () => content.value?.scrollTo(0, 0))
function reset(all: boolean) {
  if (all) state.themes = presets.map((preset) => ({ ...preset }))
  else Object.assign(theme.value, presets[state.active])
  emit('notify', all ? '已恢复 4 个预置主题' : '已重置当前主题的外观参数')
}
function color(event: Event) {
  if (event.target instanceof HTMLInputElement)
    theme.value.accent = event.target.value.toUpperCase()
}
function selectFile() {
  const file = input.value?.files?.[0]
  if (!file || !input.value) return
  input.value.value = ''
  if (
    !['image/jpeg', 'image/png', 'image/webp'].includes(file.type) ||
    file.size > 20 * 1024 * 1024
  ) {
    emit('notify', '请选择不超过 20 MB 的 JPG、PNG 或 WebP 图片')
    return
  }
  pending.value = file
}
function applyPhoto(data: string) {
  state.background = data
  pending.value = undefined
}
function escape(event: KeyboardEvent) {
  if (!props.open || event.key !== 'Escape' || event.isComposing) return
  event.stopPropagation()
  if (pending.value) pending.value = undefined
  else emit('close')
}
onMounted(() => window.addEventListener('keydown', escape, true))
onUnmounted(() => window.removeEventListener('keydown', escape, true))
</script>

<template>
  <Teleport to="body">
    <div
      class="drawer-scrim"
      :class="{ open }"
      id="drawerScrim"
      aria-hidden="true"
      @click="emit('close')"
    ></div>
    <aside
      class="drawer"
      :class="{ open }"
      id="themeDrawer"
      :inert="!open || !!pending"
      :aria-hidden="!open"
      aria-label="设置"
    >
      <div class="drawer-head">
        <div class="drawer-head-main">
          <div class="drawer-title">设置</div>
          <MpTabs v-model="tab" class="settings-tabs" :options="tabs" aria-label="设置分类">
            <template #icon="{ value }">
              <svg
                v-if="value === 'appearance'"
                class="ic"
                width="14"
                height="14"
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
              <svg
                v-else
                class="ic"
                width="14"
                height="14"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="1.7"
                stroke-linecap="round"
                stroke-linejoin="round"
              >
                <path
                  d="M3.5 7.5A2.5 2.5 0 0 1 6 5h3.6l2 2.2H18a2.5 2.5 0 0 1 2.5 2.5v6.8A2.5 2.5 0 0 1 18 19H6a2.5 2.5 0 0 1-2.5-2.5Z"
                />
                <path d="M12 11v6M9 14l3 3 3-3" />
              </svg>
            </template>
          </MpTabs>
        </div>
        <button class="icon-btn" id="closeDrawer" aria-label="关闭" @click="emit('close')">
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
            <path d="M6 6l12 12M18 6 6 18" />
          </svg>
        </button>
      </div>
      <div class="drawer-body" ref="content">
        <div class="settings-pane" data-settings-pane="appearance" :hidden="tab !== 'appearance'">
          <section class="ds">
            <div class="ds-title">
              <span class="ds-title-label">已保存主题</span>
              <span class="saved-tag"
                ><span class="dot"></span>本机 ·
                <span class="saved-count-number">{{ state.themes.length }}</span> 个</span
              >
            </div>
            <div class="theme-grid" id="themeGrid">
              <button
                v-for="(item, index) in state.themes"
                :key="item.id"
                class="theme-card"
                :data-theme="item.id"
                :class="{ active: index === state.active }"
                :aria-pressed="index === state.active"
                @click="state.active = index"
              >
                <span class="theme-thumb" :class="'thumb-' + item.scene">
                  <span class="theme-check"
                    ><svg
                      class="theme-check-icon"
                      width="12"
                      height="12"
                      viewBox="0 0 24 24"
                      fill="none"
                      stroke="currentColor"
                      stroke-width="2.2"
                      stroke-linecap="round"
                      stroke-linejoin="round"
                    >
                      <path d="m5 12.5 4.5 4.5L19 7" /></svg
                  ></span>
                </span>
                <span class="theme-card-foot"
                  ><span class="theme-name">{{ item.name }}</span
                  ><span class="theme-tag">{{ saved ? '已保存' : '未保存' }}</span></span
                >
              </button>
            </div>
            <div class="theme-note">
              这
              <span class="theme-count-number">{{ state.themes.length }}</span>
              个主题保存在本机，调整会写入当前主题。<button
                class="text-btn"
                id="resetPresets"
                @click="reset(true)"
              >
                恢复预置
              </button>
            </div>
          </section>
          <section class="ds">
            <div class="ds-title">
              <span class="ds-title-label">外观参数</span>
              <span class="ds-actions">
                <span class="saved-tag"
                  ><span class="dot"></span>{{ saved ? '自动保存' : '保存失败' }}</span
                >
                <button
                  class="reset-btn"
                  id="resetAppearance"
                  data-tooltip="重置当前主题的外观参数"
                  @click="reset(false)"
                >
                  <svg
                    class="ic"
                    width="11"
                    height="11"
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="1.9"
                    stroke-linecap="round"
                    stroke-linejoin="round"
                  >
                    <path d="M3 12a9 9 0 1 0 3-6.7L3 8" />
                    <path d="M3 3v5h5" />
                  </svg>
                  重置
                </button>
              </span>
            </div>
            <div v-for="slider in sliders" :key="slider.key" class="field">
              <div class="field-top">
                <span class="field-label">{{ slider.label }}</span>
                <span class="field-val" :data-val="slider.key">{{
                  slider.key === 'blur'
                    ? theme.blur + 'px'
                    : Math.round(theme[slider.key] * 100) + '%'
                }}</span>
              </div>
              <input
                class="theme-range-input"
                type="range"
                :data-theme-key="slider.key"
                :min="slider.min"
                :max="slider.max"
                :step="slider.step"
                :aria-label="slider.label"
                v-model.number="theme[slider.key]"
                :style="{
                  '--p': ((theme[slider.key] - slider.min) / (slider.max - slider.min)) * 100 + '%',
                }"
              />
            </div>
            <div class="field accent-field">
              <div class="field-top">
                <span class="field-label">强调色</span
                ><span class="field-val accent-val" id="accentValue">{{ theme.accent }}</span>
              </div>
              <div class="accent-row">
                <button
                  v-for="[value, label] in accents"
                  :key="value"
                  class="accent-dot"
                  :class="{ active: theme.accent === value }"
                  :aria-pressed="theme.accent === value"
                  :data-accent="value"
                  :style="{ '--c': value }"
                  :aria-label="label"
                  @click="theme.accent = value"
                ></button>
                <label class="accent-custom" :class="{ active: custom }" data-tooltip="自定义颜色">
                  <input
                    class="accent-color-input"
                    type="color"
                    id="accentColor"
                    :value="theme.accent"
                    aria-label="自定义强调色"
                    @input="color"
                  />
                </label>
              </div>
            </div>
          </section>
          <section class="ds">
            <div class="ds-title"><span class="ds-title-label">背景图片</span></div>
            <div
              class="bg-card"
              id="bgCard"
              :class="{ 'has-image': !!state.background }"
              role="group"
              aria-label="背景图片"
            >
              <button
                class="bg-card-empty"
                id="bgCardEmpty"
                aria-label="上传背景图片"
                @click="input?.click()"
              >
                <span class="bg-card-icon"
                  ><svg
                    class="ic"
                    width="19"
                    height="19"
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="1.6"
                    stroke-linecap="round"
                    stroke-linejoin="round"
                  >
                    <path d="M12 16V4M7.5 8.5 12 4l4.5 4.5M4.5 20h15" /></svg
                ></span>
                <span class="bg-card-title">上传背景图片</span>
                <span class="bg-card-sub">点击选择 JPG / PNG / WebP · 裁剪为 16:9</span>
              </button>
              <img
                v-if="state.background"
                class="bg-card-img"
                id="bgCardImg"
                :src="state.background"
                alt="背景预览"
              />
              <div v-if="state.background" class="bg-card-actions" id="bgCardActions">
                <button
                  class="bg-action primary"
                  id="btnChangeBg"
                  data-tooltip="更换背景图片"
                  aria-label="更换背景图片"
                  @click="input?.click()"
                >
                  <svg
                    class="ic"
                    width="16"
                    height="16"
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="1.8"
                    stroke-linecap="round"
                    stroke-linejoin="round"
                  >
                    <path d="M4 8h13M14 5l3 3-3 3M20 16H7M10 13l-3 3 3 3" />
                  </svg>
                </button>
                <button
                  class="bg-action danger"
                  id="btnRemoveBg"
                  data-tooltip="移除背景图片"
                  aria-label="移除背景图片"
                  @click="applyPhoto('')"
                >
                  <svg
                    class="ic"
                    width="16"
                    height="16"
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="1.8"
                    stroke-linecap="round"
                    stroke-linejoin="round"
                  >
                    <path d="M4 7h16M9 7V4.5h6V7M6.5 7l1 12.5h9L17.5 7M10 11v5M14 11v5" />
                  </svg>
                </button>
              </div>
            </div>
            <input
              type="file"
              ref="input"
              id="bgFileInput"
              accept="image/jpeg,image/png,image/webp"
              hidden
              @change="selectFile"
            />
          </section>
        </div>
        <div class="settings-pane" data-settings-pane="downloads" :hidden="tab !== 'downloads'">
          <DownloadDirectory
            :fixture
            @directory="emit('directory', $event)"
            @notify="emit('notify', $event)"
          />
        </div>
      </div>
      <div class="drawer-foot">
        <div class="foot-note">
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
            <path d="m5 12.5 4.5 4.5L19 7" />
          </svg>
          仅保存在本机，不上传云端
        </div>
        <button class="foot-btn" id="closeDrawerFooter" @click="emit('close')">完成</button>
      </div>
    </aside>
    <PhotoCrop
      v-if="pending"
      :file="pending"
      @close="pending = undefined"
      @apply="applyPhoto"
      @notify="emit('notify', $event)"
    />
  </Teleport>
</template>
