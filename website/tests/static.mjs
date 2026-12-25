import { createHash } from 'node:crypto'
import assert from 'node:assert/strict'
import { readFileSync, readdirSync, statSync } from 'node:fs'
import { join } from 'node:path'

const root = '.vitepress/dist'
const site = new URL('https://lonesomegoblin.github.io/mistport-ssh/')
const files = readdirSync(root, { recursive: true })
  .map((path) => path.replaceAll('\\', '/'))
  .filter((path) => statSync(join(root, path)).isFile())
const read = (path) => readFileSync(join(root, path), 'utf8')
const pages = files.filter((path) => path.endsWith('.html'))
const titles = new Set()
let checked = 0
function checkLink(href, page) {
  const url = new URL(href, new URL(page, site))
  assert.equal(url.origin, site.origin, href)
  assert(url.pathname.startsWith(site.pathname), 'Wrong Pages prefix ' + href)
  const path =
    decodeURIComponent(url.pathname.slice(site.pathname.length)) +
    (url.pathname.endsWith('/') ? 'index.html' : '')
  assert(files.includes(path), page + ' -> ' + path)
  if (url.hash)
    assert(
      read(path).includes('id="' + decodeURIComponent(url.hash.slice(1)) + '"'),
      page + ' -> ' + href,
    )
  checked++
}
for (const page of pages) {
  const source = read(page)
  assert(source.includes('<meta name="description" content="'), page)
  const title = source.match(/<title>([^<]+)<\/title>/)?.[1]
  assert(title && !titles.has(title), page + ' missing or duplicate title')
  titles.add(title)
  if (page !== '404.html') {
    const english = page.startsWith('en/')
    assert(pages.includes(english ? page.slice(3) : 'en/' + page), page + ' missing translation')
    assert(source.includes(english ? 'lang="en"' : 'lang="zh-CN"'), page)
    assert(source.includes('<h1'), page + ' missing heading')
  }
  for (const [, link] of source.matchAll(/\s(?:href|src)="([^"]+)"/g)) checkLink(link, page)
}
// Only reviewed captures of the offline sample may be published.
const captures = {
  'sample-profile.png': '7e3a60d2adb80162f9bb9cbc12838d9a1d4f3e383ccb65f43910aecab0c61f8e',
  'sample-editor.png': '732f1514fa26db50c039c0c718d70ba59c7f1eaf8ba7122abaf804a5d4619097',
}
for (const [file, digest] of Object.entries(captures)) {
  assert.equal(
    createHash('sha256')
      .update(readFileSync(join(root, file)))
      .digest('hex'),
    digest,
  )
}
assert.deepEqual(
  files.filter((path) => /\.(?:png|jpe?g|gif|webp|avif|bmp)$/i.test(path)).sort(),
  Object.keys(captures).sort(),
)
const thirdParty = read('THIRD-PARTY.txt')
assert(thirdParty.includes('## vitepress -') && thirdParty.includes('## @vue/runtime-core -'))
assert(!/## (search-insights|preact|@docsearch)/.test(thirdParty))
const entries = [...read('sitemap.xml').matchAll(/<loc>(.*?)<\/loc>/g)].map((match) => match[1])
assert.equal(new Set(entries).size, pages.length - 1)
for (const url of entries) checkLink(url, 'index.html')
for (const file of files) {
  assert(!/\.(?:map|exe|msi|pfx|pem|env)$/i.test(file))
  if (!/\.(?:js|css|html|json|svg)$/i.test(file)) continue
  assert(
    !/(?:[A-Z]:[\\/](?:Users|codes)[\\/]|search-insights|insights\.algolia|google-analytics|-----BEGIN [A-Z ]*PRIVATE KEY)/i.test(
      read(file),
    ),
    file,
  )
}
assert.deepEqual(readFileSync(join(root, 'LICENSE.txt')), readFileSync('../LICENSE'))
// Pin the reviewed project mark even when the client is absent from the checkout.
const mark = read('mistport.svg')
assert.equal(mark, readFileSync('public/mistport.svg', 'utf8'))
assert.equal(
  createHash('sha256').update(mark.replaceAll('\r\n', '\n')).digest('hex'),
  '62523ac4c88c128fc9a68d716a88fc0af65545e881e0dc6a17c3d1387ecf3869',
)
for (const locale of ['root', 'en'])
  assert(files.some((name) => name.includes('@localSearchIndex' + locale + '.')))
console.log(
  pages.length,
  'pages,',
  checked,
  'links and assets checked,',
  files.reduce((sum, file) => sum + statSync(join(root, file)).size, 0),
  'bytes',
)
