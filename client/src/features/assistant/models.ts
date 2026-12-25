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

// Model metadata is shown on cards before a request reaches native validation.
function looksSensitive(value: string) {
  return (
    /\b(?:sk[-_]|rk_live_|gh[pousr]_|github_pat_|glpat-|xox[a-z]-|xapp-|hf_|npm_|ya29\.|AIza|AKIA|dop_v1_)[a-z0-9._~+/=-]{4,}/i.test(
      value,
    ) ||
    /ASIA[A-Z0-9]{16}|eyJ[a-z0-9_-]+\.[a-z0-9_-]+\.[a-z0-9_-]*|\b(?:basic|bearer)\s+|(?:password|token|api[-_ ]?key|secret)\s*[:=]|private key/i.test(
      value,
    )
  )
}
function identifier(part: string) {
  return /^[a-z0-9][a-z0-9._-]*$/i.test(part) && !part.endsWith('.') && !part.includes('..')
}
export function validateModel(values: ModelForm, models: readonly Model[], editing?: string) {
  if (Object.values(values).some(looksSensitive)) return '配置疑似包含凭据，请移除后再添加'
  const name = values.name.trim()
  if (!name) return '请填写模型名称'
  if (name.length > 128 || !name.split(/[/:]/).every(identifier))
    return '请输入模型标识，最多 128 个英文字符、数字或 . _ : / -'
  if (values.providerType === 'api' && /[\p{Cc}\p{Cf}\p{Cs}\p{Zl}\p{Zp}]/u.test(values.provider))
    return '提供商名称包含不可显示的字符'
  if (
    models.some((model) => model.id !== editing && model.name.toLowerCase() === name.toLowerCase())
  )
    return '已存在同名模型'
  if (values.providerType === 'api') {
    const endpoint = values.endpoint.trim()
    if (
      !/^https:\/\/[a-z0-9.-]+(?::[1-9]\d{0,4})?(?:\/[a-z0-9._/-]*)?$/i.test(endpoint) ||
      endpoint.length > 512 ||
      !endpoint.slice(8).replace(/\/$/, '').split('/').slice(1).every(identifier) ||
      !URL.canParse(endpoint)
    )
      return '请填写完整的 HTTPS 接口地址'
    const url = new URL(endpoint)
    if (
      !url.hostname.includes('.') ||
      !/[.][a-z]{2,}$/i.test(url.hostname) ||
      url.hostname
        .split('.')
        .some(
          (part) => !part || part.startsWith('xn--') || part.startsWith('-') || part.endsWith('-'),
        )
    )
      return '请使用公共 HTTPS 域名，不含凭据、参数或片段'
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
    status: local ? '未检测' : '未验证',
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
