import { defineConfig, type DefaultTheme } from 'vitepress'

const base = '/mistport-ssh/'
const domain = 'https://lonesomegoblin.github.io'

function navigation(en: boolean): DefaultTheme.Config {
  const prefix = en ? '/en/' : '/'
  const item = (slug: string, zh: string, english: string) => ({
    text: en ? english : zh,
    link: prefix + slug,
  })
  const start = item('start', '快速开始', 'Quick start')
  const manual = item('manual', '工作台手册', 'Workbench')
  const downloads = item('download', '下载与版本', 'Downloads')
  const privacy = item('privacy', '安全与隐私', 'Security & privacy')
  const developer = item('development', '开发指南', 'Development')
  return {
    nav: [start, manual, downloads, developer],
    sidebar: [
      {
        text: en ? 'Using the preview' : '使用开发预览',
        items: [
          start,
          manual,
          item('settings', '外观与快捷键', 'Appearance & shortcuts'),
          privacy,
          item('help', '常见问题与排障', 'FAQ & troubleshooting'),
        ],
      },
      {
        text: en ? 'Project' : '项目资料',
        items: [
          downloads,
          developer,
          item('roadmap', '路线图', 'Roadmap'),
          item('changes', '更新日志', 'Changelog'),
          item('license', '开源许可', 'License'),
        ],
      },
    ],
    outline: { level: [2, 3], label: en ? 'On this page' : '本页内容' },
    docFooter: { prev: en ? 'Previous' : '上一篇', next: en ? 'Next' : '下一篇' },
    sidebarMenuLabel: en ? 'Menu' : '目录',
    returnToTopLabel: en ? 'Return to top' : '回到顶部',
    darkModeSwitchLabel: en ? 'Appearance' : '外观',
    lightModeSwitchTitle: en ? 'Use light theme' : '切换到浅色主题',
    darkModeSwitchTitle: en ? 'Use dark theme' : '切换到深色主题',
    langMenuLabel: en ? 'Language' : '语言',
    footer: {
      message: en ? 'Development preview · No installer yet' : '开发预览 · 暂无安装包',
      copyright: 'Mistport SSH · Apache-2.0',
    },
  }
}

export default defineConfig({
  title: 'Mistport SSH',
  description: '雾港 SSH 开发预览和使用手册。了解连接中心、终端、文件与 AI 助手的操作边界。',
  base,
  lang: 'zh-CN',
  head: [
    ['link', { rel: 'icon', href: base + 'mistport.svg', type: 'image/svg+xml' }],
    ['meta', { name: 'theme-color', content: '#0f2831' }],
  ],
  sitemap: { hostname: domain + base },
  vite: { build: { license: { fileName: 'THIRD-PARTY.txt' } } },
  locales: {
    root: { label: '简体中文', lang: 'zh-CN', themeConfig: navigation(false) },
    en: {
      label: 'English',
      lang: 'en',
      description:
        'A guide to the Mistport SSH development preview, its host directory, workbench and privacy boundaries.',
      themeConfig: navigation(true),
    },
  },
  themeConfig: {
    logo: '/mistport.svg',
    i18nRouting: true,
    search: {
      provider: 'local',
      options: {
        disableQueryPersistence: true,
        locales: {
          root: {
            translations: {
              button: { buttonText: '搜索文档', buttonAriaLabel: '搜索文档' },
              modal: {
                displayDetails: '显示详细内容',
                backButtonTitle: '返回',
                noResultsText: '没有找到相关页面',
                resetButtonTitle: '清空搜索',
                footer: { selectText: '选择', navigateText: '导航', closeText: '关闭' },
              },
            },
          },
        },
      },
    },
    notFound: {
      title: '未找到页面 · Page not found',
      quote: '请检查地址或从首页重新查找。 Check the link or start from home.',
      linkLabel: '返回首页 · Home',
      linkText: '返回首页 · Home',
    },
  },
})
