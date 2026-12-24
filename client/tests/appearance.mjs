import assert from 'node:assert/strict'
import { settled } from './browser.mjs'

export async function testAppearance(page, url) {
  const button = (name) => page.getByRole('button', { name, exact: true })
  const drawer = page.getByRole('complementary', { name: '设置' })
  const theme = (name) => drawer.getByRole('button', { name: new RegExp(name) })
  const active = () => page.locator('body').getAttribute('data-scene')
  const accent = () =>
    page.locator('html').evaluate((el) => getComputedStyle(el).getPropertyValue('--accent').trim())
  await page.goto(url)
  await page.locator('#openThemeTop').click()
  await drawer.waitFor()
  assert.equal(await active(), 'aurora')
  for (const [name, scene, color] of [
    ['深海冰蓝', 'ocean', '#22D3EE'],
    ['暮光紫', 'dusk', '#A78BFA'],
    ['极夜黑', 'mono', '#7DD3FC'],
    ['冷夜极光', 'aurora', '#5B8CFF'],
  ]) {
    await theme(name).click()
    assert.equal(await active(), scene)
    assert.equal(await accent(), color)
  }
  const drawerBackground = () => drawer.evaluate((el) => getComputedStyle(el).backgroundImage)
  await settled(page)
  const before = await drawerBackground()
  await drawer.getByRole('slider', { name: '面板不透明度' }).press('Home')
  await settled(page)
  assert.equal(await drawerBackground(), before)
  await button('玫瑰').click()
  assert.equal(await accent(), '#FB7185')
  await theme('暮光紫').click()
  assert.equal(await accent(), '#A78BFA')
  await theme('冷夜极光').click()
  assert.equal(await accent(), '#FB7185')
  await button('重置').click()
  assert.equal(await accent(), '#5B8CFF')
  const file = {
    name: 'background.png',
    mimeType: 'image/png',
    buffer: await page.screenshot({ clip: { x: 0, y: 0, width: 160, height: 100 } }),
  }
  const choose = async () => {
    const picked = page.waitForEvent('filechooser')
    await button('上传背景图片').click()
    await (await picked).setFiles(file)
  }
  await choose()
  const dialog = page.getByRole('dialog', { name: '裁剪背景' })
  await dialog.waitFor()
  await button('取消').click()
  assert.equal(await drawer.getByRole('img', { name: '背景预览' }).count(), 0)
  await choose()
  await dialog.getByRole('slider').press('End')
  assert.match(await dialog.innerText(), /3.0×/)
  await button('应用为背景').click()
  const preview = drawer.getByRole('img', { name: '背景预览' })
  await preview.waitFor()
  assert.deepEqual(
    await preview.evaluate(async (img) => {
      await img.decode()
      return [img.naturalWidth, img.naturalHeight]
    }),
    [1600, 900],
  )
  await drawer.getByRole('group', { name: '背景图片' }).hover()
  await button('移除背景图片').click()
  await preview.waitFor({ state: 'hidden' })
  await drawer.getByRole('tab', { name: '下载目录' }).click()
  await button('更改目录').waitFor()
  assert.equal(await button('恢复默认目录').isDisabled(), true)
  await page.keyboard.press('Home')
  await theme('深海冰蓝').click()
  await button('完成').click()
  await page
    .getByRole('main')
    .getByRole('button', { name: /^prod-web-01 / })
    .dblclick()
  await button('模型管理').waitFor()
  assert.equal(await active(), 'ocean')
  await page.locator('#openThemeTop').click()
  await theme('极夜黑').click()
  await page.keyboard.press('Escape')
  await page.locator('#backHome').click()
  assert.equal(await active(), 'mono')
  await page.reload()
  await page.locator('#openThemeTop').click()
  await drawer.waitFor()
  assert.equal(await active(), 'mono')
  await button('恢复预置').click()
  await theme('冷夜极光').click()
  await button('完成').click()
  console.log('B15 presets, crop, directory tab, navigation and reload OK')
}
