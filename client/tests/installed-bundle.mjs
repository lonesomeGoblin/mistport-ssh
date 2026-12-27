// Compare an unsigned local NSIS installation with its reviewed build inputs.
// Pass the EXE produced by Tauri (before packaging) and the installed EXE.
import { createHash } from 'node:crypto'
import { readFile, lstat, readdir, writeFile } from 'node:fs/promises'
import { dirname, resolve, basename } from 'node:path'
import { fileURLToPath } from 'node:url'
import assert from 'node:assert/strict'

const [original, installed, mode, ...extra] = process.argv.slice(2)
assert.ok(
  !extra.length && [undefined, '--record-uninstaller', '--verify-uninstaller'].includes(mode),
  'Unknown bundle check option',
)
assert.ok(original && installed, 'Expected build executable and installed executable')
assert.notEqual(resolve(original), resolve(installed))
assert.equal(basename(original), basename(installed))

function digest(data) {
  return createHash('sha256').update(data).digest('hex')
}
async function checkDirectory(path, expected) {
  const meta = await lstat(path)
  assert.ok(meta.isDirectory() && !meta.isSymbolicLink(), 'Expected an unlinked directory')
  const entries = await readdir(path)
  assert.ok(
    entries.length === expected.length && entries.every((name) => expected.includes(name)),
    'Unexpected installation layout',
  )
}

async function checkFile(path, installedCopy = false) {
  const meta = await lstat(path)
  assert.ok(
    meta.isFile() && !meta.isSymbolicLink() && meta.size > 0,
    'Expected a nonempty regular file',
  )
  // Cargo may hard-link build outputs. Each installed copy must stand alone.
  if (installedCopy) assert.equal(meta.nlink, 1, 'Unexpected hard link in installation')
}

const root = dirname(installed)
await checkDirectory(root, [basename(installed), 'licenses', 'uninstall.exe'])
const uninstaller = resolve(root, 'uninstall.exe')
await checkFile(uninstaller, true)
await checkFile(original)
await checkFile(installed, true)
const source = await readFile(original)
const binary = await readFile(installed)
// tauri-utils::platform::bundle_type uses a single in-place three-byte label.
const marker = Buffer.from('__TAURI_BUNDLE_TYPE_VAR_UNK')
const offset = source.indexOf(marker)
assert.ok(
  offset >= 0 && offset === source.lastIndexOf(marker),
  'Expected exactly one Tauri bundle marker',
)
assert.equal(source.readUInt16LE(0), 0x5a4d)
const header = source.readUInt32LE(0x3c)
assert.equal(source.readUInt32LE(header), 0x4550)
assert.equal(source.readUInt16LE(header + 4), 0x8664, 'Expected a Windows x64 executable')
const originalHash = digest(source)
source.write('NSS', offset + marker.length - 3, 3, 'ascii')
assert.equal(digest(binary), digest(source), 'Unexpected installed executable contents')

const tauri = fileURLToPath(new URL('../src-tauri/', import.meta.url))
const { bundle } = JSON.parse(await readFile(resolve(tauri, 'tauri.nsis.conf.json'), 'utf8'))
// The config drives packaging, so it cannot also define which inputs count as
// the license and notices. Check both sides before resolving any resource path.
const expectedResources = {
  '../../LICENSE': 'licenses/LICENSE',
  'target/notices/THIRD-PARTY-native.txt': 'licenses/THIRD-PARTY-native.txt',
  'target/notices/native.cdx.json': 'licenses/native.cdx.json',
  '../dist/THIRD-PARTY.txt': 'licenses/THIRD-PARTY.txt',
  '../dist/THIRD-PARTY-css-render.txt': 'licenses/THIRD-PARTY-css-render.txt',
}
assert.deepEqual(bundle.resources, expectedResources, 'Unexpected NSIS resource mapping')
const resources = Object.entries(expectedResources)
await checkDirectory(
  resolve(root, 'licenses'),
  resources.map(([, output]) => basename(output)),
)
for (const [input, output] of resources) {
  const expected = resolve(tauri, input)
  const actual = resolve(root, output)
  await checkFile(expected)
  await checkFile(actual, true)
  assert.equal(digest(await readFile(expected)), digest(await readFile(actual)), output)
}
// The two hosted builds have separate source directories. Keep the reference
// outside the installed tree and never re-enroll a build during rollback.
if (mode) {
  const reference = resolve(original) + '.uninstaller.sha256'
  const fingerprint = originalHash + ' ' + digest(await readFile(uninstaller)) + '\n'
  if (mode === '--record-uninstaller') {
    await writeFile(reference, fingerprint, { flag: 'wx' })
  } else {
    await checkFile(reference, true)
    assert.ok((await readFile(reference, 'utf8')) === fingerprint, 'Uninstaller changed')
  }
}

console.log(
  JSON.stringify({
    original: originalHash,
    installed: digest(binary),
    bytes: binary.length,
    licenses: resources.length,
  }),
)
