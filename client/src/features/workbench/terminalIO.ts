import type { IBufferLine } from '@xterm/xterm'

export const maxInputBytes = 16_384
export const encoder = new TextEncoder()

export function pasteProblem(text: string, bracketed: boolean) {
  // xterm appends ESC [ 200 ~ and ESC [ 201 ~ in bracketed paste mode.
  const limit = maxInputBytes - (bracketed ? 12 : 0)
  if (text.length > limit || encoder.encode(text).length > limit) return '粘贴内容过长，请分段输入'
  if (/[\p{Cc}\p{Cf}\p{Cs}\p{Zl}\p{Zp}]/u.test(text)) {
    return '已阻止粘贴多行文本或控制字符'
  }
}

interface TextBuffer {
  length: number
  getLine(index: number): Pick<IBufferLine, 'isWrapped' | 'translateToString'> | undefined
}

export function terminalText(buffer: TextBuffer) {
  const lines: string[] = []
  for (let index = 0; index < buffer.length; index++) {
    const line = buffer.getLine(index)
    if (!line) break
    const text = line.translateToString(!buffer.getLine(index + 1)?.isWrapped)
    if (index && line.isWrapped) lines[lines.length - 1] += text
    else lines.push(text)
  }
  while (lines.at(-1) === '') lines.pop()
  return lines.join('\n')
}
