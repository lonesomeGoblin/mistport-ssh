// Windows-only peer for the Rust transport tests. The private key stays in the
// generator's anonymous pipe and this process, never in the OS trust store.
import { spawnSync } from 'node:child_process'
import { createServer } from 'node:https'
import { isDeepStrictEqual } from 'node:util'

const host = 'api.example.com'

function identity() {
  const script = `
using namespace System.Security.Cryptography
using namespace System.Security.Cryptography.X509Certificates
$ErrorActionPreference = 'Stop'
$key = [RSA]::Create(2048)
$request = [CertificateRequest]::new('CN=api.example.com', $key, [HashAlgorithmName]::SHA256, [RSASignaturePadding]::Pkcs1)
$san = [SubjectAlternativeNameBuilder]::new()
$san.AddDnsName('api.example.com')
$request.CertificateExtensions.Add($san.Build())
$now = [DateTimeOffset]::UtcNow
$cert = $request.CreateSelfSigned($now.AddMinutes(-1), $now.AddMinutes(10))
@{cert=$cert.ExportCertificatePem(); key=$key.ExportPkcs8PrivateKeyPem()} | ConvertTo-Json -Compress
`
  const result = spawnSync('pwsh.exe', ['-NoProfile', '-NonInteractive', '-Command', script], {
    windowsHide: true,
    timeout: 15000,
    encoding: 'utf8',
  })
  if (result.status !== 0) throw new Error('Could not generate the in-memory test certificate')
  try {
    return JSON.parse(result.stdout)
  } catch {
    throw new Error('Invalid test certificate output')
  }
}

function fail() {
  // Do not include received request data or generated key material in diagnostics.
  console.error('HTTPS fixture rejected a request or exceeded its deadline')
  process.exit(1)
}

const credentials = identity()
const server = createServer(credentials, (req, res) => {
  if (
    req.socket.servername !== host ||
    req.headers.host !== `${host}:${server.address().port}` ||
    req.method !== 'POST' ||
    req.url !== '/v1/chat/completions' ||
    req.headers.authorization !== 'Bearer test-only-example' ||
    req.headers['content-type'] !== 'application/json'
  )
    fail()

  const chunks = []
  let bytes = 0
  req.on('data', (chunk) => {
    bytes += chunk.length
    if (bytes > 4096) fail()
    chunks.push(chunk)
  })
  req.on('end', () => {
    let body
    try {
      body = JSON.parse(Buffer.concat(chunks).toString('utf8'))
    } catch {
      return fail()
    }
    const model = body?.model
    if (!['success', 'echo', 'redirect', 'cancel', 'timeout'].includes(model)) fail()
    if (
      !isDeepStrictEqual(body, {
        model,
        stream: false,
        messages: [{ role: 'user', content: '测试 [已脱敏]' }],
      })
    )
      fail()

    console.log(model)
    if (model === 'cancel' || model === 'timeout') {
      res.on('close', () => console.log(model + '-closed'))
      return
    }
    if (model === 'redirect') {
      res.writeHead(307, { Location: '/unexpected' }).end()
      return
    }
    const content = model === 'echo' ? req.headers.authorization : '已收到'
    res.writeHead(200, { 'Content-Type': 'application/json' })
    res.end(
      JSON.stringify({
        choices: [{ finish_reason: 'stop', message: { role: 'assistant', content } }],
      }),
    )
  })
})

setTimeout(fail, 30000).unref()
server.listen(0, '127.0.0.1', () => {
  console.log(JSON.stringify({ port: server.address().port, cert: credentials.cert }))
})
process.stdin.on('end', () => {
  server.closeAllConnections()
  server.close()
})
process.stdin.resume()
