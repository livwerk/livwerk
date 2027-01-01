import { copyFile, mkdir, readFile, rm, writeFile } from 'node:fs/promises'
import { join } from 'node:path'
import { browser, buildMain, dir, notices, platforms } from './build.ts'
import pkg from './package.json'

const out = join(dir, 'tarballs')
const license = await readFile(join(dir, '../LICENSE'), 'utf8')
if (pkg.private !== true || !license.trim()) throw Error('Expected a private source package and a Livwerk license')
await mkdir(out, { recursive: true })

async function stage(target: string) {
  const folder = join(dir, 'packages', target)
  await rm(folder, { recursive: true, force: true })
  await mkdir(folder, { recursive: true })
  return folder
}

async function pack(folder: string, manifest: { name: string; files: string[]; [key: string]: unknown }) {
  const info = { ...manifest, version: pkg.version, repository: pkg.repository, license: 'SEE LICENSE IN LICENSE', files: [...manifest.files, 'LICENSE'] }
  await writeFile(join(folder, 'LICENSE'), license)
  await writeFile(join(folder, 'package.json'), JSON.stringify(info, null, 2) + '\n')
  await Bun.$`npm pack --ignore-scripts --pack-destination ${out}`.cwd(folder)
}

if (process.argv[2] === 'native') {
  for (const { name, target, os, cpu, source } of await platforms()) {
    const folder = await stage(target)
    await copyFile(source, join(folder, 'livwerk.node'))
    const libc = os === 'linux' ? { libc: ['glibc'] } : {}
    const description = 'Native Node-API binding for @livwerk/cli on ' + target + (os === 'linux' ? ' (glibc 2.35+, libstdc++ with GLIBCXX_3.4.30)' : '')
    await pack(folder, { name, description, os: [os], cpu: [cpu], ...libc, main: 'livwerk.node', files: ['livwerk.node', ...await notices(folder, target)] })
  }
}

if (process.argv[2] === 'native' || process.argv[2] === 'cli') {
  await buildMain()
  const folder = await stage('cli')
  await mkdir(join(folder, 'dist'))
  for (const file of pkg.files) await copyFile(join(dir, file), join(folder, file))
  const { name, description, type, engines, bin, files, exports, optionalDependencies } = pkg
  await pack(folder, { name, description, type, engines, bin, files, exports, optionalDependencies })
} else if (process.argv[2] === 'wasm') {
  const folder = await stage('wasm')
  const dest = join(folder, 'dist')
  await mkdir(dest)
  await browser(dest)
  for (const file of ['browser.js', 'shared.js']) await copyFile(join(dir, file), join(folder, file))
  const model = await readFile(join(dir, 'model.ts'), 'utf8')
  const types = model.match(/^export type Project[^]*?^export interface Result[^]*?^}/m)?.[0]
  if (!types) throw Error('Missing browser Project or Result declarations')
  await writeFile(join(folder, 'index.d.ts'), [
    'export declare const version: string', types,
    'export declare function run(input: string | Project): Promise<Result>', '',
  ].join('\n'))
  const entry = { types: './index.d.ts', default: './browser.js' }
  await pack(folder, {
    name: '@livwerk/wasm', type: 'module', types: entry.types, main: entry.default,
    exports: { '.': entry, './browser': entry, './dist/*': './dist/*' },
    files: ['browser.js', 'shared.js', 'index.d.ts', 'dist/browser-worker.js', 'dist/version.js',
      'dist/es-module-lexer.LICENSE', 'dist/acorn.LICENSE', 'dist/kit.js', 'dist/model.wasm', ...await notices(folder, 'wasm')],
  })
} else throw Error('Expected native, cli or wasm')
