const encoder = new TextEncoder()

// Only single printable lines can be offered for a terminal action. This
// checks framing, not shell semantics. The user must review the actual line.
export function isSingleLineCommand(text: string) {
  return (
    text.length <= 4096 &&
    !!text.trim() &&
    !/[\p{Cc}\p{Cf}\p{Cs}\p{Default_Ignorable_Code_Point}\u2800]|[^\S ]/u.test(text) &&
    encoder.encode(text).length <= 4096
  )
}

export type ReplyPart =
  | { kind: 'text'; text: string }
  | { kind: 'code'; text: string; language: string; actionable: boolean }

// Parse closed fences only. Replies never become HTML, URLs, or tool calls.
export function splitReply(text: string): ReplyPart[] {
  const parts: ReplyPart[] = []
  const lines = text.replace(/\r\n/g, '\n').split('\n')
  let start = 0
  let open = -1
  let language = ''
  for (let i = 0; i < lines.length; i++) {
    if (open < 0) {
      const match = /^```([^\x60]*)$/.exec(lines[i])
      if (!match) continue
      open = i
      language = match[1].trim()
      continue
    }
    if (!/^```[ \t]*$/.test(lines[i])) continue
    if (open > start) parts.push({ kind: 'text', text: lines.slice(start, open).join('\n') })
    const code = lines.slice(open + 1, i).join('\n')
    const shell = /^(?:bash|shell|sh|zsh)?$/i.test(language)
    parts.push({
      kind: 'code',
      text: code,
      language: language || '代码',
      actionable: shell && isSingleLineCommand(code),
    })
    start = i + 1
    open = -1
    if (parts.length >= 64) break
  }
  if (start < lines.length) parts.push({ kind: 'text', text: lines.slice(start).join('\n') })
  return parts
}
