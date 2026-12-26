import { spawnSync } from 'node:child_process'
import {
  copyFile,
  link,
  lstat,
  mkdir,
  mkdtemp,
  rename,
  rm,
  symlink,
  writeFile,
} from 'node:fs/promises'
import { join } from 'node:path'
import { expect, it, onTestFinished } from 'vitest'

// Exercise the actual CLI on a private tree. The synthetic PE headers are data only.
async function installation() {
  const parent = join(import.meta.dirname, '../test-results')
  await mkdir(parent, { recursive: true })
  if (!(await lstat(parent)).isDirectory()) throw new Error('Expected a local test directory')
  const root = await mkdtemp(join(parent, 'bundle-'))
  onTestFinished(() => rm(root, { recursive: true }))
  const app = join(root, 'installed')
  const tauri = join(root, 'src-tauri')
  const script = join(root, 'tests/installed-bundle.mjs')
  const original = join(root, 'mistport-ssh.exe')
  const installed = join(app, 'mistport-ssh.exe')
  await mkdir(join(app, 'licenses'), { recursive: true })
  await mkdir(tauri)
  await mkdir(join(root, 'tests'))
  await copyFile(join(import.meta.dirname, 'installed-bundle.mjs'), script)
  const resources: Record<string, string> = {}
  for (const name of [
    'LICENSE',
    'THIRD-PARTY-css-render.txt',
    'THIRD-PARTY-native.txt',
    'THIRD-PARTY.txt',
    'native.cdx.json',
  ]) {
    resources[name] = 'licenses/' + name
    await writeFile(join(tauri, name), name)
    await writeFile(join(app, 'licenses', name), name)
  }
  await writeFile(join(tauri, 'tauri.nsis.conf.json'), JSON.stringify({ bundle: { resources } }))
  const data = Buffer.alloc(256)
  data.write('MZ')
  data.writeUInt32LE(64, 60)
  data.write('PE', 64)
  data.writeUInt16LE(0x8664, 68)
  data.write('__TAURI_BUNDLE_TYPE_VAR_UNK', 96)
  await writeFile(original, data)
  data.write('__TAURI_BUNDLE_TYPE_VAR_NSS', 96)
  await writeFile(installed, data)
  await writeFile(join(app, 'uninstall.exe'), 'test')
  function check() {
    const result = spawnSync(process.execPath, [script, original, installed], {
      encoding: 'utf8',
      timeout: 10000,
    })
    if (result.error) throw result.error
    return result
  }
  function rejected(reason: string) {
    const result = check()
    expect(result.status).toBe(1)
    expect(result.stderr).toContain(reason)
  }
  return { root, app, check, rejected }
}

it('仅接受带 NSIS 标记和五项匹配资源的安装副本', async () => {
  const { app, check, rejected } = await installation()
  const result = check()
  expect(result.status, result.stderr).toBe(0)
  expect(JSON.parse(result.stdout)).toMatchObject({ licenses: 5, bytes: 256 })
  await writeFile(join(app, 'licenses/LICENSE'), 'changed')
  rejected('licenses/LICENSE')
})

it.each(['extra.dll', 'licenses/extra.txt'])('拒绝未列出的安装文件 %s', async (file) => {
  const { app, rejected } = await installation()
  await writeFile(join(app, file), 'unexpected')
  rejected('Unexpected installation layout')
})

it('拒绝指向安装目录外同内容资源的目录链接', async () => {
  const { app, root, rejected } = await installation()
  const notices = join(app, 'licenses')
  const outside = join(root, 'other')
  await rename(notices, outside)
  await symlink(outside, notices, 'junction')
  rejected('Expected an unlinked directory')
})

it('拒绝存在额外硬链接的安装文件', async () => {
  const { app, root, rejected } = await installation()
  await link(join(app, 'licenses/LICENSE'), join(root, 'shared'))
  rejected('Unexpected hard link in installation')
})

it('拒绝链接到实际安装位置的根目录', async () => {
  const { app, root, rejected } = await installation()
  const target = join(root, 'other')
  await rename(app, target)
  await symlink(target, app, 'junction')
  rejected('Expected an unlinked directory')
})

it('拒绝缺少清单的安装副本', async () => {
  const { app, root, rejected } = await installation()
  await rename(join(app, 'licenses/native.cdx.json'), join(root, 'missing'))
  rejected('Unexpected installation layout')
})

it('拒绝空的卸载器', async () => {
  const { app, rejected } = await installation()
  await writeFile(join(app, 'uninstall.exe'), '')
  rejected('Expected a nonempty regular file')
})
