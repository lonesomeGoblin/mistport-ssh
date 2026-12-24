export function language(path: string) {
  const known: Record<string, string> = {
    js: 'JavaScript',
    ts: 'TypeScript',
    vue: 'Vue',
    json: 'JSON',
    html: 'HTML',
    conf: 'Nginx',
    env: 'Dotenv',
    log: 'Log',
    md: 'Markdown',
    lock: 'Yarn',
  }
  return Object.hasOwn(known, path.split('.').at(-1) ?? '')
    ? known[path.slice(path.lastIndexOf('.') + 1)]
    : 'Text'
}

function style(token: string, next: string) {
  if (/^(?:\/\*|\/\/|#|<!--)/.test(token)) return 'comment'
  if (/^['"`]/.test(token)) return /^\s*:/.test(next) ? 'key' : 'string'
  if (/^\d/.test(token) || token === 'WARN') return 'number'
  if (token === 'ERROR') return 'error'
  if (/^\w/.test(token)) {
    if (/^\s*\(/.test(next)) return 'call'
    return /^[A-Z_]+$/.test(token) ? 'key' : 'keyword'
  }
  return /^<.+/.test(token) ? 'key' : 'punct'
}

export function highlight(text: string) {
  // Keep large buffers editable without creating a DOM node for each token.
  if (text.length > 65536) return [{ text, kind: '' }]
  const token =
    /\/\*[\s\S]*?\*\/|<!--[\s\S]*?-->|(?<!:)\/\/[^\n]*|#[^\n]*|"(?:\\.|[^"\\\n])*"|'(?:\\.|[^'\\\n])*'|`(?:\\.|[^`\\])*`|\b(?:import|export|from|const|let|var|return|if|else|class|function|new|async|await|default|throw|interface|type|true|false|null|undefined|server|location|http|events|listen|include|proxy_pass|proxy_set_header|worker_processes|user|server_name)\b|\b(?:ERROR|WARN|INFO)\b|\b\d+(?:\.\d+)?\b|\b[\w$]+(?=\s*\()|<\/?[\w-]+|\b[A-Z_]{2,}\b|[{}()[\],;:=<>?]/g
  const parts: { text: string; kind: string }[] = []
  let start = 0
  for (const match of text.matchAll(token)) {
    if (match.index > start) parts.push({ text: text.slice(start, match.index), kind: '' })
    start = match.index + match[0].length
    parts.push({ text: match[0], kind: 'tok-' + style(match[0], text.slice(start, start + 50)) })
  }
  parts.push({ text: text.slice(start), kind: '' })
  return parts
}
