<script setup lang="ts">
import { computed } from 'vue'
import { useData, withBase } from 'vitepress'

const { lang } = useData()
const en = computed(() => lang.value === 'en')
const href = (path: string) => withBase((en.value ? '/en/' : '/') + path + '.html')
const paths = [
  [
    'start',
    '查找一台主机',
    'Find a host',
    '按名称搜索，按空格查看路径。',
    'Search by name and press Space to inspect the route.',
  ],
  [
    'manual',
    '保留工作现场',
    'Keep your place',
    '返回连接中心，再打开同一台主机。',
    'Return to the directory, then reopen the same host.',
  ],
  [
    'privacy',
    '确认数据边界',
    'Check your data',
    '了解哪些内容只在当前窗口保留。',
    'See which changes live only in this window.',
  ],
] as const
</script>

<template>
  <main class="harbor">
    <section class="coast">
      <img class="shore" :src="withBase('/coast.svg')" alt="" width="950" height="610" />
      <div class="intro">
        <p class="signal">
          <span></span>{{ en ? 'Development preview' : '开发预览' }} <i></i> Windows x64
        </p>
        <h1>{{ en ? 'Mistport SSH' : '雾港 SSH' }}</h1>
        <p class="lede">
          {{ en ? 'Switch hosts. Keep your terminals.' : '切换主机，保留打开的终端。' }}
        </p>
        <p class="explain">
          {{
            en
              ? 'Explore terminal tabs, file drafts and model selection in the offline preview guide. Client source and installers are pending release.'
              : '了解离线样例中的多终端、文件草稿与模型切换。客户端源码和安装包尚未发布，暂不支持真实连接。'
          }}
        </p>
        <div class="actions">
          <a class="guide" :href="href('start')"
            >{{ en ? 'Read the guide' : '阅读预览指南' }} <span aria-hidden="true">→</span></a
          >
          <a class="status" :href="href('download')">{{
            en ? 'Release status' : '查看发布状态'
          }}</a>
        </div>
      </div>
    </section>
    <section class="routes">
      <div>
        <h2>{{ en ? 'Field guide' : '操作指南' }}</h2>
        <a :href="href('help')">{{ en ? 'Troubleshooting' : '常见问题与排障' }} ↗</a>
      </div>
      <ol>
        <li v-for="([slug, zhTitle, enTitle, zhDesc, enDesc], index) in paths" :key="slug">
          <a :href="href(slug)">
            <span class="number">0{{ index + 1 }}</span>
            <strong>{{ en ? enTitle : zhTitle }}</strong>
            <span class="short">{{ en ? enDesc : zhDesc }}</span><span aria-hidden="true">→</span>
          </a>
        </li>
      </ol>
    </section>
  </main>
</template>
