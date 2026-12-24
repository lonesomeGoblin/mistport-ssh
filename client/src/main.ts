import { createApp, h } from 'vue'
import { NConfigProvider, darkTheme, zhCN } from 'naive-ui'
import 'virtual:uno.css'
import './styles/mp1.css'
import App from './app/App.vue'
import { DesktopGateway } from './gateways/desktop'

async function start() {
  const gateway =
    import.meta.env.MODE === 'fixture'
      ? new (await import('./gateways/fixture')).FixtureGateway()
      : new DesktopGateway()
  createApp({
    render: () =>
      h(
        NConfigProvider,
        { theme: darkTheme, locale: zhCN, abstract: true },
        { default: () => h(App, { gateway }) },
      ),
  }).mount('#app')
}
start().catch(() => {
  const root = document.getElementById('app')
  if (root) root.textContent = '雾港 SSH 初始化失败，请检查本地安装文件。'
})
