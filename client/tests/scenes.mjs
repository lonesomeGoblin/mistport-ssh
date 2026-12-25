import { mkdir, writeFile } from 'node:fs/promises'
import { join, resolve } from 'node:path'
import assert from 'node:assert/strict'
import {
  sampleAppearance,
  sampleDirectory,
  sceneIds,
  sceneSize,
  sceneBrowsers,
  rasterMode,
  openAppearance,
  isolated,
  serve,
  settled,
  staticFrame,
} from './browser.mjs'

const dir = resolve(process.argv[2])
await mkdir(dir)
const site = await serve()
const results = []
try {
  for await (const { id, browser } of sceneBrowsers(sceneIds)) {
    const size = sceneSize(id)
    const { context, page, errors } = await isolated(browser, site.url, size)
    const button = (name) => page.getByRole('button', { name, exact: typeof name === 'string' })
    const host = page.getByRole('main').getByRole('button', { name: /^prod-web-01 / })
    try {
      await page.addInitScript(sampleDirectory)
      if (id === 'S01') await page.addInitScript(sampleAppearance)
      await page.goto(site.url)
      await host.waitFor()
      assert.equal(
        await page
          .getByRole('main')
          .getByRole('button', { name: /加入收藏|取消收藏/ })
          .count(),
        9,
      )
      await context.setOffline(true)
      if (id.startsWith('W') || id === 'D03' || id === 'D02') {
        await host.click()
        await settled(page)
        await button('连接并打开终端').waitFor()
      }
      if (id.startsWith('W') || id === 'D03') {
        await button('连接并打开终端').click()
        await page.getByRole('log', { name: '终端输出' }).waitFor()
        await settled(page)
      }
      switch (id) {
        case 'D03':
          await button('← 连接中心').click()
          await host.click()
          await settled(page)
          await button('返回工作台').waitFor()
          break
        case 'D04':
          await button('＋ 新建连接').click()
          await page.getByRole('dialog').waitFor()
          break
        case 'W02':
          await button('app').click()
          await page.getByRole('tabpanel', { name: '文件' }).waitFor()
          break
        case 'W03':
          await button('server.js').click()
          await page.getByRole('textbox', { name: '编辑 server.js' }).waitFor()
          break
        case 'W04':
          await page.getByRole('tab', { name: '监控' }).click()
          await page.getByRole('tabpanel', { name: '系统监控' }).waitFor()
          break
        case 'W05':
          await button('下载队列').click()
          await button('关闭下载队列').waitFor()
          break
        case 'W06':
          await button(/qwen2.5-coder/).click()
          await page.getByRole('listbox', { name: '切换模型' }).waitFor()
          break
        case 'W07':
          await button('模型管理').click()
          await page.getByRole('dialog').waitFor()
          break
        case 'W08':
          await button('隐藏 AI 助手').click()
          await button('显示 AI 助手').waitFor()
          break
        case 'W10':
          await button('切换 AI 会话').click()
          await page.keyboard.press('Home')
          await page.getByRole('listbox').waitFor()
          break
        case 'S01':
          await openAppearance(page)
          break
      }
      await staticFrame(page)
      await page.screenshot({ path: join(dir, 'candidate', id + '.png') })
      assert.deepEqual(errors, [])
      console.log(id, 'PASS')
    } catch (error) {
      console.error(id, error.message.slice(0, 400), errors)
      await page.screenshot({ path: join(dir, 'failed', id + '.png') })
      process.exitCode = 1
      errors.push(error.message)
    } finally {
      results.push({ id, size, browser: browser.version(), raster: rasterMode(id), errors })
      await context.close()
    }
  }
} finally {
  await writeFile(join(dir, 'run.json'), JSON.stringify({ results }, null, 2))
  await site.close()
}
