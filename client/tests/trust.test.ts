import { createSSRApp } from 'vue'
import { renderToString, type SSRContext } from 'vue/server-renderer'
import { describe, expect, it } from 'vitest'
import TrustDialog from '../src/features/trust/TrustDialog.vue'
import { parseTrustPrompt, type TrustPrompt } from '../src/features/trust/trust'

const first: TrustPrompt = {
  role: 'target',
  host: 'lab.example.invalid',
  port: 22,
  viaJump: true,
  algorithm: 'ssh-ed25519',
  fingerprint: 'SHA256:RqtpV1PW2INxdZ4st0k4Pyx0NjnIDlVwnrR1PaZNBNU',
  previous: null,
}
const previous = {
  algorithm: 'ssh-ed25519',
  fingerprint: 'SHA256:EgTlCiwzi8pL3T0ZXQxeID4y39F1nIYBAvxsiCQ87HE',
}
const changed: TrustPrompt = {
  ...first,
  role: 'jump',
  viaJump: false,
  host: 'gate.example.invalid',
  previous,
  fingerprint: 'SHA256:N5U3a1D1VqmUDMGV5mZJHRvmh7VHmVwXsd0lT/Lqj2M',
}

describe('信任请求边界', () => {
  it('接受直连、跳板及其目标主机，保留完整地址和两次指纹', () => {
    for (const prompt of [
      first,
      changed,
      { ...first, viaJump: false, host: 'localhost', port: 1 },
      { ...first, host: 'example.invalid.' },
      { ...first, host: '127.0.0.1', port: 65535 },
      { ...first, host: '2001:db8::1' },
      { ...first, host: '::ffff:192.0.2.1' },
    ]) {
      expect(parseTrustPrompt(prompt)).toEqual(prompt)
    }
  })

  it('拒绝未知字段、缺失的历史、角色矛盾和无效端口', () => {
    for (const value of [
      null,
      [],
      {},
      { ...first, extra: true },
      { ...first, previous: undefined },
      { ...first, role: 'proxy' },
      { ...first, role: 'jump' },
      { ...first, viaJump: 1 },
      ...[0, 65536, 1.5, NaN, '22'].map((port) => ({ ...first, port })),
    ]) {
      expect(() => parseTrustPrompt(value)).toThrow('主机指纹核验信息无效')
    }
  })

  it('拒绝歧义地址、控制符、超长名称与非法 IP', () => {
    for (const host of [
      '',
      null,
      ' host',
      'a.b\n',
      'a\u202eb',
      'a@b',
      'a:22',
      'a..b',
      '-a.b',
      'a-.b',
      'a'.repeat(64),
      'ab.'.repeat(85),
      '127.01.0.1',
      '256.0.0.1',
      '1.2.3',
      '127.0.0.1.',
      '[::1]',
      '::1%zone',
      ':::',
      '::1]/path',
      '::1\n',
    ]) {
      expect(() => parseTrustPrompt({ ...first, host })).toThrow('主机指纹核验信息无效')
    }
  })

  it('两次指纹均须为 Ed25519、规范的无填充 SHA256，且变更必须真实不同', () => {
    for (const invalid of [
      { algorithm: 'ssh-rsa' },
      { fingerprint: null },
      { fingerprint: first.fingerprint + '=' },
      { fingerprint: first.fingerprint.slice(0, -1) },
      { fingerprint: first.fingerprint.slice(0, -1) + 'V' },
      { fingerprint: first.fingerprint.replace('SHA256:', 'MD5:') },
      { fingerprint: changed.fingerprint.replace('/', '_') },
    ]) {
      expect(() => parseTrustPrompt({ ...first, ...invalid })).toThrow()
      expect(() =>
        parseTrustPrompt({ ...changed, previous: { ...previous, ...invalid } }),
      ).toThrow()
    }
    expect(() => parseTrustPrompt({ ...first, ...previous, previous })).toThrow()
    expect(() => parseTrustPrompt({ ...changed, previous: { ...previous, extra: true } })).toThrow()
  })
})

async function renderDialog(prompt: TrustPrompt) {
  const context: SSRContext = {}
  await renderToString(createSSRApp(TrustDialog, { prompt }), context)
  return context.teleports?.body ?? ''
}

describe('信任核验对话框', () => {
  it('首次连接完整展示主机、路径、算法与指纹，确认默认禁用', async () => {
    const html = await renderDialog(first)
    expect(html).toContain('核对目标主机指纹')
    expect(html).toContain('lab.example.invalid:22')
    expect(html).toContain('本机 → 已核验的跳板机 → 目标主机')
    expect(html).toContain(first.algorithm)
    expect(html).toContain(first.fingerprint)
    expect(html).toContain('type="checkbox"')
    expect(html).not.toContain(' checked')
    expect(html).toMatch(/<button[^>]*disabled[^>]*>\s*信任并继续/)
  })

  it('直连和跳板机的首次核验不暗示已通过跳板', async () => {
    const direct = await renderDialog({ ...first, viaJump: false, host: '::1' })
    expect(direct).toContain('[::1]:22')
    expect(direct).toContain('本机 → 目标主机')
    expect(direct).not.toContain('跳板')
    const jump = await renderDialog({ ...changed, previous: null })
    expect(jump).toContain('核对跳板机指纹')
    expect(jump).toContain('本机 → 跳板机')
  })

  it('跳板或目标指纹变更时完整展示两次指纹，只有返回按钮', async () => {
    for (const prompt of [changed, { ...first, previous }]) {
      const html = await renderDialog(prompt)
      const role = prompt.role === 'jump' ? '跳板机' : '目标主机'
      expect(html).toContain(role + '指纹已变更，连接已阻止')
      expect(html).toContain('尚未向' + role + '发送认证信息')
      expect(html).toContain(previous.fingerprint)
      expect(html).toContain(prompt.fingerprint)
      expect(html).not.toContain('checkbox')
      expect(html).not.toContain('信任并继续')
      expect(html).toContain('返回连接中心')
      expect(html.match(/<button\b/g)).toHaveLength(1)
    }
  })
})
