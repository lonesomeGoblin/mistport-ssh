export interface Model {
  id: string
  providerType: 'local' | 'api'
  provider: string
  name: string
  context: string
  tags: string[]
  size: string
  endpoint: string
  status: string
  idle?: boolean
}

export interface ModelForm {
  providerType: Model['providerType']
  provider: string
  name: string
  context: string
  tags: string
  endpoint: string
}

export function validateModel(values: ModelForm, models: readonly Model[], editing?: string) {
  const name = values.name.trim()
  if (!name) return '请填写模型名称'
  if (
    models.some((model) => model.id !== editing && model.name.toLowerCase() === name.toLowerCase())
  )
    return '已存在同名模型'
  if (values.providerType === 'api') {
    const endpoint = values.endpoint.trim()
    if (!URL.canParse(endpoint)) return '请填写完整的 HTTPS 接口地址'
    const url = new URL(endpoint)
    if (url.protocol !== 'https:' || url.username || url.password || url.search || url.hash)
      return '请使用不含凭据、参数或片段的 HTTPS 接口地址'
  }
  return ''
}

export function createModel(values: ModelForm, id: string): Model {
  const local = values.providerType === 'local'
  const tags = Array.from(
    new Set(
      values.tags
        .split(/[,，、]/)
        .map((tag) => tag.trim())
        .filter(Boolean),
    ),
  )
  return {
    id,
    providerType: values.providerType,
    name: values.name.trim(),
    provider: local ? 'Ollama' : values.provider.trim() || '自定义 API',
    endpoint: local ? '本机 11434' : values.endpoint.trim(),
    context: values.context.trim() || '32K',
    tags: tags.length ? tags : ['自定义'],
    size: local ? '未知' : 'API',
    idle: true,
    status: local ? '未检测' : '待配置',
  }
}

export interface Conversation {
  id: string
  title: string
  source: string
  question?: string
  time?: string
  text: string
  command?: string
  after?: string
  note?: string
}
