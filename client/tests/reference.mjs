// Run against a fresh, verified private MP-1 export only.
import { mkdir } from 'node:fs/promises'
import { join, resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import assert from 'node:assert/strict'
import {
  sampleAppearance,
  sampleDirectory,
  sceneIds,
  sceneSize,
  sceneBrowsers,
  openAppearance,
  isolated,
  staticFrame,
} from './browser.mjs'
const root = resolve(process.argv[2])
const output = join(root, 'recapture')
await mkdir(output)
for await (const { id, browser } of sceneBrowsers(['interaction', ...sceneIds])) {
  const url = pathToFileURL(join(root, 'reference', (id === 'S01' ? 'D01' : id) + '.html')).href
  const { page, context, errors } = await isolated(browser, url, sceneSize(id))
  try {
    if (id !== 'interaction') await page.addInitScript(sampleDirectory)
    if (id === 'S01') await page.addInitScript(sampleAppearance)
    await page.goto(url)
    if (id === 'S01') await openAppearance(page)
    if (id === 'W10') await page.keyboard.press('Home')
    await staticFrame(page)
    if (id === 'interaction') {
      const status = await page.locator('#statusSessionCount').innerText()
      console.log(id, status)
      assert.match(
        status,
        /PASS/,
        await page
          .locator('body > pre')
          .first()
          .textContent({ timeout: 200 })
          .catch(() => status),
      )
    } else {
      await page.screenshot({ path: join(output, id + '.png') })
      console.log(id, 'captured')
    }
    assert.deepEqual(errors, [])
  } finally {
    await context.close()
  }
}
