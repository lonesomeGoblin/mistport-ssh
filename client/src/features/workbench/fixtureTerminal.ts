import type { Terminal } from '../../domain/types'
import type { Run } from './terminal'

function example({ user, name, tags }: Terminal['host']): Run[] {
  const lower = tags.toLowerCase()
  if (lower.includes('postgres'))
    return [
      ['', ' pg_isready -h 127.0.0.1 -p 5432\n'],
      ['ok', '127.0.0.1:5432 - accepting connections\n'],
    ]
  if (lower.includes('redis'))
    return [
      ['', ' redis-cli ping\n'],
      ['msg', 'PONG\n'],
    ]
  if (lower.includes('dev'))
    return [
      ['', ' whoami\n'],
      ['msg', user + '\n'],
    ]
  if (lower.includes('lab') || lower.includes('jump'))
    return [
      ['', ' hostname\n'],
      ['msg', name + '\n'],
    ]
  const service = lower.includes('api')
    ? 'app-api'
    : lower.includes('web')
      ? 'nginx'
      : lower.includes('worker')
        ? 'app-worker'
        : null
  if (service)
    return [
      ['', ' systemctl is-active ' + service + '\n'],
      ['ok', 'active\n'],
    ]
  return [
    ['', ' uname -srm\n'],
    ['msg', 'Linux 6.8.0 x86_64\n'],
  ]
}
export function fixtureTerminal({ host, ordinal }: Terminal): Run[] {
  const user = host.user + '@' + host.name
  const prompt: Run[] = [
    ['prompt', user],
    ['muted', ':'],
    ['path', '~'],
    ['muted', '$'],
  ]
  const showHistory = host.id === 'c1' && ordinal === 1 && user === 'deploy@prod-web-01'
  const history: Run[] = showHistory
    ? [
        ['', '\n'],
        ...prompt,
        ['', ' uptime\n 10:24:38 up 41 days,  3:12,  2 users,  load average: 0.42, 0.31, 0.28\n\n'],
        ...prompt,
        ['', ' docker ps --format "table {{.Names}}\\t{{.Status}}\\t{{.Ports}}"\n'],
        ['head', 'NAMES          STATUS        PORTS'],
        ['', '\n'],
        ['name', 'nginx-proxy'],
        ['', '    '],
        ['ok', 'Up 12 days'],
        ['', '    '],
        ['dim', '0.0.0.0:80->80/tcp, 0.0.0.0:443->443/tcp'],
        ['', '\n'],
        ['name', 'api-server'],
        ['', '     '],
        ['ok', 'Up 3 weeks'],
        ['', '    '],
        ['dim', '127.0.0.1:8080->8080/tcp'],
        ['', '\n'],
        ['name', 'redis'],
        ['', '          '],
        ['ok', 'Up 3 weeks'],
        ['', '    '],
        ['dim', '6379/tcp'],
        ['', '\n\n'],
        ...prompt,
        ['', ' docker logs --tail 3 api-server\n'],
        ['dim', '2026-12-21T02:22:05Z'],
        ['', ' '],
        ['err', 'ERROR'],
        ['', ' '],
        ['msg', 'upstream timeout after 3000ms'],
        ['', '\n'],
        ['dim', '2026-12-21T02:22:07Z'],
        ['', ' '],
        ['warn', 'WARN '],
        ['', ' '],
        ['msg', 'retrying request id=8e4f2a'],
        ['', '\n'],
        ['dim', '2026-12-21T02:22:07Z'],
        ['', ' '],
        ['err', 'ERROR'],
        ['', ' '],
        ['msg', 'upstream timeout after 3000ms'],
        ['', '\n\n'],
        ...prompt,
        ['', ' curl -sI localhost:8080/health | head -1\n'],
        ['err', 'HTTP/1.1 502 Bad Gateway'],
        ['', '\n\n'],
        ...prompt,
        ['', ' free -h\n'],
        [
          'head',
          '               total        used        free      shared  buff/cache   available',
        ],
        ['', '\n'],
        ['msg', 'Mem:'],
        ['', '           7.7Gi       3.1Gi       412Mi        84Mi       4.2Gi       4.4Gi\n'],
        ['msg', 'Swap:'],
        ['', '             0B          0B          0B\n\n'],
        ...prompt,
        ['', ' df -h /\n'],
        ['head', 'Filesystem      Size  Used Avail Use% Mounted on'],
        ['', '\n/dev/sda1        79G   34G   41G  46% /\n'],
      ]
    : [['', '\n'], ...prompt, ...example(host)]
  return [
    [
      'muted',
      'Last login: Sun Dec 21 10:24:31 2026 from 10.0.0.24' +
        (ordinal > 1 ? ' · 终端 ' + ordinal : ''),
    ],
    ...history,
    ['prompt', user],
    ['muted', ':~$'],
    ['', ' '],
  ]
}
