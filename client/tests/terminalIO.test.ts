import { describe, expect, it } from 'vitest'
import { pasteProblem, terminalText } from '../src/features/workbench/terminalIO'

describe('粘贴到活动终端', () => {
  it('允许单行可见文本，按 UTF-8 字节计数并为括号粘贴预留空间', () => {
    expect(pasteProblem('echo 雾港', true)).toBeUndefined()
    expect(pasteProblem('a'.repeat(16384), false)).toBeUndefined()
    expect(pasteProblem('a'.repeat(16385), false)).toBeTruthy()
    expect(pasteProblem('a'.repeat(16384 - 12), true)).toBeUndefined()
    expect(pasteProblem('a'.repeat(16384 - 11), true)).toBeTruthy()
    expect(pasteProblem('中'.repeat(5462), false)).toBeTruthy()
  })

  it('整段拒绝多行、控制字符、双向文本覆盖及伪装的粘贴结束标记', () => {
    for (const text of [
      '一\n二',
      '一\r二',
      'echo\tok',
      '\x00',
      '\x7f',
      '\x9b',
      '\x1b[201~',
      'echo\u2028more',
      '\u2029',
      '\u202e',
      '\u2066',
      '\u200b',
      '\ud800',
    ])
      expect(pasteProblem(text, false)).toBeTruthy()
  })
})

describe('终端菜单复制', () => {
  it('拼合软换行、保留行内空格与真实空行，排除未使用的屏幕末尾', () => {
    const lines = [
      ['正文  ', false],
      ['第二段    ', true],
      ['  ', false],
      ['更多', false],
      ['', false],
    ] as const
    expect(
      terminalText({
        length: lines.length,
        getLine(index) {
          const row = lines[index]
          if (!row) return undefined
          return {
            isWrapped: row[1],
            translateToString: (trim) => (trim ? row[0].trimEnd() : row[0]),
          }
        },
      }),
    ).toBe('正文  第二段\n\n更多')
  })
})
