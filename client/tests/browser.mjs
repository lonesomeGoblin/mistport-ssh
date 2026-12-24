import { fileURLToPath } from 'node:url'
import { chromium } from 'playwright-core'
import { preview } from 'vite'
import assert from 'node:assert/strict'

export function rasterMode(id) {
  return id === 'S01' ? 'default' : 'full'
}

export function launch(id) {
  return chromium.launch({
    channel: 'msedge',
    headless: true,
    chromiumSandbox: true,
    args:
      rasterMode(id) === 'default'
        ? ['--disable-gpu']
        : ['--disable-gpu', '--disable-partial-raster'],
  })
}
// Both drivers use the same preset per scene, chosen before the first navigation.
export async function* sceneBrowsers(ids) {
  for (const id of ids) {
    const browser = await launch(id)
    try {
      console.log(id, rasterMode(id), browser.version())
      yield { id, browser }
    } finally {
      await browser.close()
    }
  }
}

export async function serve(mode = 'fixture') {
  const server = await preview({
    root: fileURLToPath(new URL('../', import.meta.url)),
    mode,
    preview: { host: '127.0.0.1', port: 0, open: false },
  })
  const address = server.httpServer.address()
  assert(address && typeof address !== 'string')
  return { url: 'http://127.0.0.1:' + address.port + '/', close: () => server.close() }
}
export async function isolated(browser, url, [width, height] = [1440, 900]) {
  const context = await browser.newContext({
    viewport: { width, height },
    locale: 'zh-CN',
    deviceScaleFactor: 1,
    serviceWorkers: 'block',
    acceptDownloads: false,
  })
  const errors = []
  const origin = new URL(url).origin
  await context.route('**/*', (route) => {
    const target = new URL(route.request().url())
    if (target.origin === origin && (target.protocol !== 'file:' || target.href === url))
      return route.continue()
    errors.push('Unexpected request to ' + target.origin)
    return route.abort()
  })
  const page = await context.newPage()
  page.setDefaultTimeout(5500)
  page.on('pageerror', (error) => errors.push(error.message))
  page.on('console', (message) => {
    if (message.type() === 'error') errors.push(message.text())
  })
  return { context, page, errors }
}
export async function settled(page) {
  await page.mouse.move(0, 0)
  await page.evaluate(async () => {
    await document.fonts.ready
    const paint = () => new Promise((resolve) => requestAnimationFrame(resolve))
    await paint()
    await paint()
    await Promise.allSettled(
      document
        .getAnimations()
        .filter((a) => a.effect?.getTiming().iterations !== Infinity)
        .map((a) => a.finished),
    )
    await paint()
  })
}

export const sceneIds = [
  'D01',
  'D02',
  'D03',
  'D04',
  'D05',
  'W01',
  'W02',
  'W03',
  'W04',
  'W05',
  'W06',
  'W07',
  'W08',
  'W09',
  'W10',
  'S01',
]
export function sceneSize(id) {
  return id === 'D05' ? [390, 844] : id === 'W09' ? [1024, 768] : [1440, 900]
}

export async function openAppearance(page) {
  await page.getByRole('button', { name: '主题', exact: true }).click()
  await page.getByRole('tab', { name: '外观与主题' }).waitFor()
  await settled(page)
}

// Reconstruct one cold-start timeline. Subsequent actions sample the settled layout.
// The sample times reproduce clipped text drawing. The historical frame rate is unknown.
export function sampleDirectory() {
  let firstOpen = true
  window.addEventListener('transitionrun', async (event) => {
    if (!event.target.matches('#directory.peek') || event.propertyName !== 'grid-template-columns')
      return
    const active = document
      .getAnimations()
      .filter(
        (a) =>
          a instanceof CSSTransition &&
          a.effect?.target?.matches('#directory, #directory .dir-preview') &&
          a.playState === 'running',
      )
    if (!active.length) return
    const sample = firstOpen
    firstOpen = false
    try {
      for (const a of active) {
        a.pause()
        a.currentTime = 0
      }
      const paint = () => new Promise((resolve) => requestAnimationFrame(resolve))
      const duration = Math.max(...active.map((a) => a.effect.getTiming().duration))
      await paint()
      for (let time = 49.955; sample && time < duration; time += 33.28) {
        for (const a of active) {
          if (a.playState === 'idle')
            throw new Error('Directory transition cancelled during capture')
          a.currentTime = Math.min(a.effect.getTiming().duration, time)
        }
        await paint()
      }
      for (const a of active) {
        if (a.playState === 'idle')
          throw new Error('Directory transition cancelled before settlement')
        a.finish()
      }
    } finally {
      // A cancelled sibling must never leave settled() waiting on paused transitions.
      for (const a of active) if (a.playState === 'paused') a.cancel()
    }
  })
}

// Align only the two continuously animated effects. Normal-speed behavior is checked separately.
export async function staticFrame(page) {
  await settled(page)
  await page.evaluate(async () => {
    for (const animation of document.getAnimations()) {
      if (!(animation instanceof CSSAnimation)) continue
      if (!['blink', 'queue-shimmer'].includes(animation.animationName)) continue
      animation.pause()
      await animation.ready
      animation.currentTime = 849
    }
    await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)))
  })
}
