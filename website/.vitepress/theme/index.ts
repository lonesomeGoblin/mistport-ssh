import DefaultTheme from 'vitepress/theme-without-fonts'
import { useData, type Theme } from 'vitepress'
import { watch } from 'vue'
import HarborHome from './HarborHome.vue'
import SampleScreen from './SampleScreen.vue'
import './style.css'

export default {
  extends: DefaultTheme,
  setup() {
    if (import.meta.env.SSR || import.meta.env.DEV) return
    const { page } = useData()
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
