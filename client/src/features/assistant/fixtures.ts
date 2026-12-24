import type { Conversation, Model } from './models'

export function fixtureModels(): Model[] {
  return [
    {
      id: 'qwen25-coder',
      name: 'qwen2.5-coder',
      provider: 'Ollama',
      providerType: 'local',
      tags: ['代码', '工具调用'],
      context: '32K',
      size: '4.7 GB',
      endpoint: '本机 11434',
      status: '运行中',
    },
    {
      id: 'llama32',
      name: 'llama3.2',
      provider: 'Ollama',
      providerType: 'local',
      tags: ['通用', '长上下文'],
      context: '128K',
      size: '2.0 GB',
      endpoint: '本机 11434',
      status: '可加载',
      idle: true,
    },
    {
      id: 'nomic-embed',
      name: 'nomic-embed-text',
      provider: 'Ollama',
      providerType: 'local',
      tags: ['向量'],
      context: '8K',
      size: '274 MB',
      endpoint: '本机 11434',
      status: '可加载',
      idle: true,
    },
    {
      id: 'deepseek-chat',
      name: 'deepseek-chat',
      provider: 'DeepSeek',
      providerType: 'api',
      tags: ['代码', '推理'],
      context: '64K',
      size: 'API',
      endpoint: 'api.deepseek.com',
      status: '密钥已配置',
    },
    {
      id: 'gpt-4o-mini',
      name: 'gpt-4o-mini',
      provider: 'OpenAI',
      providerType: 'api',
      tags: ['通用', '视觉'],
      context: '128K',
      size: 'API',
      endpoint: 'api.openai.com',
      status: '密钥已配置',
    },
  ]
}

export function fixtureConversations(): Conversation[] {
  return [
    {
      id: 'ai-nginx',
      title: 'Nginx 502 排查',
      source: '本地',
      question: 'nginx 一直报 502，帮我看看是什么原因？',
      time: '10:24',
      text: '看到 `api-server` 的日志里连续出现 upstream timeout，nginx 返回 502 是上游超时导致的。先抓最近的日志确认：',
      command: 'docker logs -n 50 api-server',
      after: '如果输出里仍然是 timeout，下一步检查容器的连接限制和上游响应时间。',
      note: '由本地模型处理，内容不会上传',
    },
    {
      id: 'ai-docker',
      title: 'Docker 容器反复重启',
      source: '本地',
      question: 'api-server 容器每隔几分钟重启一次，帮我查查原因。',
      time: '18:42',
      text: '先确认退出码和重启次数，再查看最近一次崩溃前的日志。可以运行 `docker ps` 和 `docker logs --tail 80 api-server`，把结果发给我继续分析。',
    },
    {
      id: 'ai-disk',
      title: '磁盘占用突然升高',
      source: '本地',
      question: '/var 目录占用突然变大，帮我定位。',
      time: '16:08',
      text: '先扫描占用最大的子目录，优先检查日志轮转和容器数据目录，可以运行 `du -xh --max-depth=2 /var | sort -h | tail -15`。',
    },
    {
      id: 'ai-ssh',
      title: 'SSH 登录失败排查',
      source: '本地',
      question: '新服务器密钥登录提示权限不足，怎么排查？',
      time: '09:30',
      text: '先确认 `~/.ssh` 与 `authorized_keys` 权限，再检查 `/var/log/auth.log` 和 sshd 的公钥认证配置。',
    },
  ]
}
