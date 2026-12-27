import assert from 'node:assert/strict'
import { readFileSync, readdirSync } from 'node:fs'
import { createServer } from 'node:http'
import { join } from 'node:path'
import { chromium } from 'playwright-core'

const root = '.vitepress/dist'
const prefix = '/mistport-ssh/'
const files = readdirSync(root, { recursive: true, withFileTypes: true }).filter((entry) =>
  entry.isFile(),
)
const assets = new Map(
  files.map((entry) => {
    const path = join(entry.parentPath, entry.name)
    return [prefix + path.slice(root.length + 1).replaceAll('\\', '/'), path]
  }),
)
const types = {
  css: 'text/css',
  html: 'text/html',
  js: 'text/javascript',
  svg: 'image/svg+xml',
  png: 'image/png',
  json: 'application/json',
}
const server = createServer((request, response) => {
  const path = new URL(request.url, 'http://127.0.0.1').pathname
  const asset = assets.get(path.endsWith('/') ? path + 'index.html' : path)
  if (!asset) response.statusCode = 404
  const file = asset || join(root, '404.html')
  response.setHeader(
    'Content-Type',
    (types[file.split('.').pop()] || 'text/plain') + '; charset=utf-8',
  )
  response.end(readFileSync(file))
})
await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve))
let browser
try {
  browser = await chromium.launch({
    channel: process.env.MISTPORT_BROWSER || 'msedge',
    chromiumSandbox: true,
  })
  const origin = 'http://127.0.0.1:' + server.address().port
  const errors = []
  for (const [locale, width] of [
    ['', 1440],
    ['en/', 1440],
    ['', 390],
    ['en/', 320],
  ]) {
    const context = await browser.newContext({
      viewport: { width, height: 900 },
      colorScheme: 'light',
      serviceWorkers: 'block',
    })
    const page = await context.newPage()
    page.setDefaultTimeout(5000)
    await page.route('**/*', (route) => {
      const url = new URL(route.request().url())
      if (url.origin === origin && url.pathname.startsWith(prefix)) return route.continue()
      errors.push('Unexpected request ' + url.origin)
      return route.abort()
    })
    const unexpectedDialog = (dialog) => {
      errors.push('Unexpected ' + dialog.type() + ' on ' + page.url())
      return dialog.dismiss()
    }
    page.on('dialog', unexpectedDialog)
    page.on('pageerror', (error) => errors.push(error.message))
    page.on('response', (response) => {
      if (response.status() >= 400 && !response.url().endsWith('/missing.html'))
        errors.push(response.url())
    })
    const base = origin + prefix + locale
    await page.goto(base)
    await page.locator('.guide').waitFor()
    const navigation = await page.evaluate(() =>
      performance.getEntriesByType('navigation')[0].toJSON(),
    )
    console.log('Loopback homepage load ms', Math.round(navigation.loadEventEnd))
    assert(await page.locator('img.shore').evaluate((img) => img.complete && img.naturalWidth > 0))
    const checkWidth = async () =>
      assert(
        await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth),
        page.url() + ' overflow at ' + width,
      )
    await checkWidth()
    if (width > 700) {
      await page.getByRole('switch').first().click()
      await page.waitForFunction(() => document.documentElement.classList.contains('dark'))
    }
    await page.locator('.guide').focus()
    await page.keyboard.press('Enter')
    await page.waitForURL(base + 'start.html')
    await page.locator('.vp-doc h1').waitFor()
    await checkWidth()
    if (width > 700) {
      await page.getByRole('button', { name: locale ? 'Language' : '语言', exact: true }).click()
      await page.getByRole('link', { name: locale ? '简体中文' : 'English', exact: true }).click()
      await page.waitForURL(origin + prefix + (locale ? '' : 'en/') + 'start.html')
      await page.goto(base + 'start.html')
    }
    await page.keyboard.press('Control+k')
    const search = page.getByRole('searchbox')
    await search.fill(locale ? 'Workbench' : '工作台')
    const result = page
      .getByRole('option')
      .filter({ hasText: locale ? 'Workbench' : '工作台' })
      .first()
    await result.waitFor()
    await result.click()
    await search.waitFor({ state: 'hidden' })
    assert(page.url().startsWith(base))
    await checkWidth()
    for (const path of assets.keys()) {
      if (
        !path.startsWith(prefix + locale) ||
        path.slice((prefix + locale).length).includes('/') ||
        !path.endsWith('.html') ||
        path.endsWith('/404.html')
      )
        continue
      await page.goto(origin + path)
      await page.locator('h1').first().waitFor()
      if (/\/(?:index|start|manual)\.html$/.test(path)) {
        const scene = path.endsWith('/start.html') ? 'profile' : 'editor'
        const link = page.locator('.sample-screen a')
        const image = link.locator('img')
        await image.scrollIntoViewIfNeeded()
        await image.evaluate((img) => img.decode())
        assert.equal(await link.getAttribute('href'), prefix + 'sample-' + scene + '.png')
        assert.equal(await link.getAttribute('target'), '_blank')
        assert.equal(await image.getAttribute('src'), await link.getAttribute('href'))
        assert.match(await image.getAttribute('alt'), locale ? /^(The |A )/ : /[\u4e00-\u9fff]/)
        assert.deepEqual(
          await image.evaluate((img) => [img.naturalWidth, img.naturalHeight]),
          [1280, 800],
        )
        await link.focus()
        assert(await link.evaluate((element) => element === document.activeElement))
        const withinFigure = await page.locator('.sample-screen').evaluate((figure) => {
          const bottom = figure.getBoundingClientRect().bottom
          return [...figure.querySelectorAll('span, figcaption')].every(
            (item) => item.getBoundingClientRect().bottom <= bottom + 1,
          )
        })
        assert(withinFigure, path + ' caption extends beyond the screenshot block')
        const [tab] = await Promise.all([
          context.waitForEvent('page', { timeout: 5000 }),
          page.keyboard.press('Enter'),
        ])
        await tab.waitForLoadState()
        assert.equal(tab.url(), origin + (await link.getAttribute('href')))
        assert.equal(await tab.evaluate(() => window.opener === null), true)
        await tab.locator('img').evaluate((img) => img.decode())
        await tab.close()
      }
      await checkWidth()
    }
    // Search is lazy. A tab opened before a deployment may lose either
    // the search dialog or its locale index, without a route change.
    const searchChunk =
      width > 700 ? 'VPLocalSearchBox' : '@localSearchIndex' + (locale ? 'en' : 'root')
    const target = base + 'start.html'
    const removedSearch = (url) =>
      url.origin === origin && url.pathname.startsWith(prefix + 'assets/chunks/' + searchChunk + '.')
    await page.goto(target)
    await page.waitForLoadState('networkidle')
    let reloads = 0
    const countReload = (request) => {
      if (request.isNavigationRequest() && request.url() === target) reloads++
    }
    page.on('request', countReload)
    let blockedSearch = 0
    await page.route(
      removedSearch,
      (route) => {
        blockedSearch++
        return route.abort('failed')
      },
      { times: 1 },
    )
    page.off('dialog', unexpectedDialog)
    const prompt = page.waitForEvent('dialog')
    const shortcut = page.keyboard.press('Control+k')
    const dialog = await prompt
    page.on('dialog', unexpectedDialog)
    assert.equal(dialog.type(), 'confirm')
    assert.match(dialog.message(), locale ? /Reload/ : /刷新/)
    if (locale) {
      await dialog.dismiss()
      await shortcut
      if (searchChunk.startsWith('@localSearchIndex')) {
        await search.waitFor()
        await page.keyboard.press('Escape')
      }
      await search.waitFor({ state: 'hidden' })
      const manual = page.locator('.vp-doc a[href$="/manual.html"]').first()
      await manual.focus()
      assert(await manual.evaluate((link) => link === document.activeElement))
      assert.equal(page.url(), target)
      assert.equal(reloads, 0)
      await page.reload()
    } else {
      await Promise.all([page.waitForEvent('load'), dialog.accept(), shortcut])
    }
    await page.waitForLoadState('networkidle')
    assert.equal(blockedSearch, 1)
    assert.equal(page.url(), target)
    assert.equal(reloads, 1)
    page.off('request', countReload)
    await page.keyboard.press('Control+k')
    await search.fill(locale ? 'Workbench' : '工作台')
    await result.waitFor()
    await page.keyboard.press('Escape')
    await search.waitFor({ state: 'hidden' })
    console.log(locale || 'zh/', width, 'search recovered after missing', searchChunk)

    // A stale hash map can point to a removed module even after the router
    // retries. Keep the first-load (.lean.js) assets and HTML available.
    async function recoverPage(name, target, link, content) {
      const chunk = prefix + 'assets/' + (locale ? 'en_' : '') + name + '.md.'
      let blocked = 0
      let documents = 0
      let maps = 0
      const count = (request) => {
        if (request.isNavigationRequest() && request.url() === target) documents++
        if (request.url() === origin + prefix + 'hashmap.json') maps++
      }
      page.on('request', count)
      const removed = (url) =>
        url.origin === origin &&
        url.pathname.startsWith(chunk) &&
        url.pathname.endsWith('.js') &&
        !url.pathname.endsWith('.lean.js')
      await page.route(removed, (route) => {
        blocked++
        return route.abort('failed')
      })
      await link.click()
      await page.waitForURL(target)
      await content.waitFor()
      await page.waitForLoadState('networkidle')
      page.off('request', count)
      await page.unroute(removed)
      assert(blocked > 0)
      assert.equal(maps, 1)
      assert.equal(documents, 1)
      await checkWidth()
    }

    await page.goto(base + 'start.html')
    await recoverPage(
      'manual',
      base + 'manual.html',
      page.locator('.vp-doc a[href$="/manual.html"]').first(),
      page.locator('.vp-doc h1', { hasText: locale ? 'Workbench guide' : '工作台手册' }),
    )

    let missingDocuments = 0
    page.on('request', (request) => {
      if (request.isNavigationRequest() && request.url() === base + 'missing.html') missingDocuments++
    })
    await page.goto(base + 'missing.html')
    await page.getByText('未找到页面 · Page not found', { exact: true }).waitFor()
    await page.waitForLoadState('networkidle')
    assert.equal(missingDocuments, 1)
    await recoverPage(
      'index',
      base,
      page.getByRole('link', { name: '返回首页 · Home' }),
      page.locator('.guide'),
    )
    console.log(locale || 'zh/', width, 'manual and home recovered after stale map retry')
    console.log(locale || 'zh/', width, 'home, keyboard, search, 404 OK')
    await context.close()
  }
  assert.deepEqual(errors, [])
} finally {
  await browser?.close()
  server.close()
}
