import { launch, serve, isolated, sampleDirectory, settled } from './browser.mjs'
import { once } from 'node:events'
import assert from 'node:assert/strict'
const browser = await launch()
const site = await serve()
try {
  const { page, errors } = await isolated(browser, site.url)
  await page.addInitScript(sampleDirectory)
  await page.goto(site.url)
  await page.evaluate(() => {
    window.addEventListener('transitionrun', function interrupt(event) {
      if (event.target.id !== 'directory' || event.propertyName !== 'grid-template-columns') return
      window.removeEventListener('transitionrun', interrupt)
      const paused = document
        .getAnimations()
        .filter((a) => a instanceof CSSTransition && a.playState === 'paused')
      if (paused.length < 2) throw new Error('Missing transitions')
      paused.at(-1).cancel()
    })
  })
  const cancelled = once(page, 'pageerror', { signal: AbortSignal.timeout(5500) })
  await page
    .getByRole('main')
    .getByRole('button', { name: /^prod-web-01 / })
    .click()
  await cancelled
  const remaining = await page.evaluate(
    () =>
      document.getAnimations().filter((a) => a instanceof CSSTransition && a.playState === 'paused')
        .length,
  )
  assert.equal(remaining, 0)
  assert.equal(errors.length, 1)
  assert.match(errors[0], /Directory transition cancelled/)
  await settled(page)
  console.log('settled after cancellation')
} finally {
  await browser.close()
  await site.close()
}
