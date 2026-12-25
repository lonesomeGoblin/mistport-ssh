<script setup lang="ts">
import { computed } from 'vue'
import { useData, withBase } from 'vitepress'

const props = defineProps<{ scene: 'profile' | 'editor' }>()
const { lang } = useData()
const en = computed(() => lang.value === 'en')
const src = computed(() => withBase(`/sample-${props.scene}.png`))
const description = computed(() => {
  if (props.scene === 'profile') {
    return en.value
      ? 'The lab-a profile with demo as the user, port 22 and SSH Agent selected.'
      : '新建 lab-a 连接，用户名为 demo，端口为 22，已选择 SSH Agent。'
  }
  return en.value
    ? 'The file tree on the left, server.js open in the editor and a sample conversation on the right.'
    : '左侧是文件树，中间打开了 server.js，右侧是示例对话。'
})
</script>

<template>
  <figure class="sample-screen">
    <a :href="src" target="_blank" rel="noopener">
      <img
        :src="src"
        :alt="description"
        width="1280"
        height="800"
        loading="lazy"
        decoding="async"
      />
      <span>{{ en ? 'Open full size in a new tab' : '在新标签页查看原图' }} ↗</span>
    </a>
    <figcaption>
      {{
        en
          ? 'Offline sample in Chinese. All data is fictional.'
          : '离线样例截图，主机、文件和对话均为虚构数据。'
      }}
    </figcaption>
  </figure>
</template>

<style scoped>
.sample-screen {
  max-width: 1088px;
  margin: 28px auto;
  font-size: 14px;
  line-height: 1.6;
  color: var(--vp-c-text-2);
}
.harbor .sample-screen {
  margin-top: 48px;
}
.sample-screen a {
  display: block;
  color: var(--vp-c-brand-1);
  text-decoration: none;
}
.sample-screen img {
  display: block;
  width: 100%;
  height: auto;
  margin: 0;
  border-radius: 12px;
}
.sample-screen span {
  float: right;
  margin-left: 14px;
}
.sample-screen span,
.sample-screen figcaption {
  margin-top: 12px;
}
.sample-screen a:hover span,
.sample-screen a:focus-visible span {
  text-decoration: underline;
}
@media (max-width: 600px) {
  .sample-screen span {
    display: block;
    float: none;
    margin-left: 0;
  }
  .sample-screen figcaption {
    margin-top: 4px;
  }
}
</style>
