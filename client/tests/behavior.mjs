import assert from 'node:assert/strict'
import { launch, isolated, serve } from './browser.mjs'
const suites = ['directory', 'workbench', 'assistant', 'appearance', 'layout']
for (const name of process.argv.slice(2)) assert.ok(suites.includes(name), 'Unknown suite: ' + name)
const browser = await launch()
const site = await serve()
try {
  for (const name of suites) {
    if (process.argv.length > 2 && !process.argv.slice(2).includes(name)) continue
    const { context, page, errors } = await isolated(browser, site.url)
    try {
      const module = await import('./' + name + '.mjs')
      await module['test' + name[0].toUpperCase() + name.slice(1)](page, site.url)
      assert.deepEqual(errors, [])
      console.log(name, 'PASS')
    } catch (error) {
      console.error(name, error, errors)
      process.exitCode = 1
    } finally {
      await context.close()
    }
  }
} finally {
  await browser.close()
  await site.close()
}
