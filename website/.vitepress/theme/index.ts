import DefaultTheme from 'vitepress/theme-without-fonts'
import { useData, withBase, type Theme } from 'vitepress'
import { onMounted, onUnmounted, watch } from 'vue'
import HarborHome from './HarborHome.vue'
import SampleScreen from './SampleScreen.vue'
import './style.css'

export default {
  extends: DefaultTheme,
  setup() {
    if (import.meta.env.SSR || import.meta.env.DEV) return
    const { page, lang } = useData()

    // Search chunks are loaded on demand, outside the router's retry path.
    // Only offer a reload for a failed local search import. A reader may
    // prefer to keep this page open while offline.
    const chunks = new URL(withBase('/assets/chunks/'), window.location.href).href
    function onPreloadError(event: Event) {
      if (!('payload' in event) || !(event.payload instanceof TypeError)) return
      const file = event.payload.message.split(chunks)[1]
      if (!file || !/^(VPLocalSearchBox|@localSearchIndex(root|en))\.[\w-]+\.js$/.test(file)) return
      event.preventDefault()
      const prompt = lang.value === 'en'
        ? 'Search could not load. Reload this page? Open search again after reloading.'
        : '搜索加载失败。要刷新本页吗？刷新后请重新打开搜索。'
      if (window.confirm(prompt)) window.location.reload()
    }
    onMounted(() => window.addEventListener('vite:preloadError', onPreloadError))
    onUnmounted(() => window.removeEventListener('vite:preloadError', onPreloadError))

    // A stale chunk map can exhaust the router's retry after deployment.
    // Watch each navigation, even from a 404. Skip the initial page so a
    // genuinely missing URL cannot trigger a reload loop.
    watch(page, (next) => {
      if (next.isNotFound) window.location.reload()
    })
  },
  enhanceApp({ app }) {
    app.component('HarborHome', HarborHome)
    app.component('SampleScreen', SampleScreen)
  },
} satisfies Theme
