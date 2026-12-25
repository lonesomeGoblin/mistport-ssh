import DefaultTheme from 'vitepress/theme-without-fonts'
import type { Theme } from 'vitepress'
import HarborHome from './HarborHome.vue'
import SampleScreen from './SampleScreen.vue'
import './style.css'

export default {
  extends: DefaultTheme,
  enhanceApp({ app }) {
    app.component('HarborHome', HarborHome)
    app.component('SampleScreen', SampleScreen)
  },
} satisfies Theme
