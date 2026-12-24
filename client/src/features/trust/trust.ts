interface HostKey {
  algorithm: string
  fingerprint: string
}

export interface TrustPrompt extends HostKey {
  role: 'jump' | 'target'
  host: string
  port: number
  viaJump: boolean
  previous: HostKey | null
}

function hasFields(value: unknown, fields: string[]): value is Record<string, unknown> {
  return (
    value !== null &&
    typeof value === 'object' &&
    !Array.isArray(value) &&
    Object.keys(value).length === fields.length &&
    fields.every((key) => Object.hasOwn(value, key))
  )
}

function isHost(host: unknown): host is string {
  if (typeof host !== 'string' || host.length > 254) return false
  if (host.includes(':')) {
    // Bracketed URL parsing validates IPv6 without resolving or normalizing the displayed host.
    return /^[\da-f:.]+$/i.test(host) && URL.canParse('http://[' + host + ']/')
  }
  if (/^[\d.]+$/.test(host)) {
    const parts = host.split('.')
    return (
      parts.length === 4 && parts.every((p) => /^(0|[1-9]\d{0,2})$/.test(p) && Number(p) <= 255)
    )
  }
  const dns = host.endsWith('.') ? host.slice(0, -1) : host
  return (
    dns.length <= 253 &&
    dns.split('.').every((label) => /^[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?$/i.test(label))
  )
}

const invalid = '主机指纹核验信息无效'

function parseKey({ algorithm, fingerprint }: Record<string, unknown>): HostKey {
  // A 32-byte digest leaves two zero bits in the last unpadded Base64 digit.
  if (
    algorithm !== 'ssh-ed25519' ||
    typeof fingerprint !== 'string' ||
    !/^SHA256:[A-Za-z0-9+/]{42}[AEIMQUYcgkosw048]$/.test(fingerprint)
  )
    throw new Error(invalid)
  return { algorithm, fingerprint }
}

export function parseTrustPrompt(value: unknown): TrustPrompt {
  if (
    !hasFields(value, ['role', 'host', 'port', 'viaJump', 'algorithm', 'fingerprint', 'previous'])
  ) {
    throw new Error(invalid)
  }
  const { role, host, port, viaJump, previous } = value
  if (
    (role !== 'jump' && role !== 'target') ||
    typeof viaJump !== 'boolean' ||
    (role === 'jump' && viaJump) ||
    !isHost(host) ||
    typeof port !== 'number' ||
    !Number.isInteger(port) ||
    port < 1 ||
    port > 65535 ||
    (previous !== null && !hasFields(previous, ['algorithm', 'fingerprint']))
  )
    throw new Error(invalid)
  const key = parseKey(value)
  const trusted = previous === null ? null : parseKey(previous)
  if (trusted?.fingerprint === key.fingerprint) throw new Error(invalid)
  return { role, host, port, viaJump, ...key, previous: trusted }
}
