import { copyFile, mkdir, readdir, readFile, rm, stat, writeFile } from 'node:fs/promises'
import { createHash } from 'node:crypto'
import { dirname, join } from 'node:path'
import pkg from './package.json'

export const dir = import.meta.dir
const site = join(dir, '../site')
const lexer = join(site, 'node_modules/es-module-lexer')
const dist = join(dir, 'dist')

export async function platforms() {
  return Promise.all(Object.entries(pkg.optionalDependencies).map(async ([name, version]) => {
    const match = /^@livwerk\/((linux|win32|darwin)-(x64|arm64))$/.exec(name)
    if (!match || version !== pkg.version) throw Error('Invalid platform dependency: ' + name)
    const [, target, os, cpu] = match
    const source = join(dir, 'native', target, 'livwerk.node')
    const file = await stat(source)
    if (!file.isFile() || !file.size) throw Error('Missing native addon: ' + source)
    return { name, target, os, cpu, source }
  }))
}

async function bundle(dest: string, entry: string, target: 'node' | 'browser') {
  const output = await Bun.build({
    entrypoints: [entry], outdir: dest, target, format: 'esm', minify: true,
    plugins: [{ name: 'site-lexer', setup(build) {
      if (target === 'browser') build.onResolve({ filter: /^\.\/kit\.js$/ }, () => ({ path: './kit.js', external: true }))
      build.onResolve({ filter: /^es-module-lexer$/ }, () => ({ path: join(lexer, 'dist/lexer.js') }))
    }}],
  })
  if (!output.success) throw new AggregateError(output.logs, 'Livwerk build failed')
  await copyFile(join(lexer, 'LICENSE'), join(dest, 'es-module-lexer.LICENSE'))
  await copyFile(join(site, 'node_modules/acorn/LICENSE'), join(dest, 'acorn.LICENSE'))
  await writeFile(join(dest, 'version.js'), 'export const version = ' + JSON.stringify(pkg.version) + '\n')
}

export async function browser(dest: string) {
  const assets = join(site, 'public/forge')
  const info = JSON.parse(await readFile(join(assets, 'version.json'), 'utf8'))
  const digest = (data: Uint8Array | string) => createHash('sha256').update(data).digest('hex')
  const wasm = await readFile(join(assets, 'forge.wasm'))
  const kit = await readFile(join(assets, 'kit.js'))
  const hash = digest((digest(wasm) + digest(kit)).toUpperCase()).slice(0, 12)
  if (pkg.version !== info.version || info.wasm !== wasm.length || info.kit !== kit.length || hash !== info.hash) {
    throw Error('Rebuild the matching Livwerk web kernel and kit before packaging')
  }
  await bundle(dest, join(dir, 'browser-worker.ts'), 'browser')
  await writeFile(join(dest, 'model.wasm'), wasm)
  await writeFile(join(dest, 'kit.js'), kit)
}

export async function notices(folder: string, platform: string) {
  const root = join(dir, '..')
  const wasm = platform === 'wasm'
  const targets: Record<string, string> = {
    'win32-x64': 'x86_64-pc-windows-msvc', 'linux-x64': 'x86_64-unknown-linux-gnu', wasm: 'wasm32-wasip1',
  }
  const target = targets[platform]
  if (!target) throw Error('Missing notice target: ' + platform)
  const crate = wasm ? 'forge-web' : 'livwerk-node'
  const tree = await Bun.$`cargo tree --frozen -p ${crate} --target ${target} -e normal --prefix none`.cwd(root).text()
  const metadata = await Bun.$`cargo metadata --frozen --format-version 1 --filter-platform ${target}`.cwd(root).json()
  const parts = new Map<string, string[]>()
  function add(name: string, text: string) {
    const body = text.trim()
    if (!body) throw Error('Empty notice for ' + name)
    if (!parts.has(body)) parts.set(body, [])
    parts.get(body)!.push(name)
  }
  const apache = await readFile(join(root, 'fonts/Apache-2.0.txt'), 'utf8')
  const packages = new Set(tree.trim().split(/\r?\n/).map(line => line.split(' (')[0]))
  if (!packages.has('engine-forge v' + pkg.version)) throw Error('Mismatched engine version')
  for (const id of [...packages].sort()) {
    const dep = metadata.packages.find((p: { name: string; version: string }) => p.name + ' v' + p.version === id)
    if (!dep) throw Error('Missing package metadata: ' + id)
    if (metadata.workspace_members.includes(dep.id)) continue
    const base = dirname(dep.manifest_path)
    const files = (await readdir(base)).filter(f => /^(license|unlicense|copying|copyright|notice)([._-]|$)/i.test(f))
    if (dep.name === 'fontdue') files.push('licenses/rust-lang/libm', 'licenses/xi-editor/xi-unicode')
    if (dep.name === 'basis-universal-sys') {
      const vendor = 'vendor/basis_universal/'
      for (const f of ['LICENSE', 'LICENSES/BSD.txt', 'LICENSES/Zlib.txt', 'OpenCL/license.txt', 'zstd/LICENSE']) files.push(vendor + f)
    }
    if (!files.length) {
      if (!dep.license?.includes('Apache-2.0')) throw Error('Missing license for ' + id)
      add(id, apache)
    }
    for (const file of files.sort()) add(id + ' / ' + file, await readFile(join(base, file), 'utf8'))
    if (dep.name === 'meshopt') {
      const header = await readFile(join(base, 'vendor/src/meshoptimizer.h'), 'utf8')
      const notice = header.match(/Copyright \(c\) [^]*?THE SOFTWARE\./)?.[0]
      if (!notice) throw Error('Missing meshoptimizer MIT notice')
      add('meshoptimizer', notice.replace(/^ \* ?/gm, ''))
    }
  }
  const fonts = await readFile(join(root, 'fonts/NOTICE'), 'utf8')
  add('DejaVu Sans (subset)', fonts.split('```')[1])
  add('Droid Sans Fallback (subset) — Digitized data copyright Google Corporation © 2006', apache)
  if (!wasm) add('Intel Open Image Denoise weights', await readFile(join(root, 'gpu/src/oidn_small.LICENSE.txt'), 'utf8'))
  const sysroot = (await Bun.import { copyFile, mkdir, readdir, readFile, rm, stat, writeFile } from 'node:fs/promises'
import { createHash } from 'node:crypto'
import { dirname, join } from 'node:path'
import pkg from './package.json'

export const dir = import.meta.dir
const site = join(dir, '../site')
const lexer = join(site, 'node_modules/es-module-lexer')
const dist = join(dir, 'dist')

export async function platforms() {
  return Promise.all(Object.entries(pkg.optionalDependencies).map(async ([name, version]) => {
    const match = /^@livwerk\/((linux|win32|darwin)-(x64|arm64))$/.exec(name)
    if (!match || version !== pkg.version) throw Error('Invalid platform dependency: ' + name)
    const [, target, os, cpu] = match
    const source = join(dir, 'native', target, 'livwerk.node')
    const file = await stat(source)
    if (!file.isFile() || !file.size) throw Error('Missing native addon: ' + source)
    return { name, target, os, cpu, source }
  }))
}

async function bundle(dest: string, entry: string, target: 'node' | 'browser') {
  const output = await Bun.build({
    entrypoints: [entry], outdir: dest, target, format: 'esm', minify: true,
    plugins: [{ name: 'site-lexer', setup(build) {
      if (target === 'browser') build.onResolve({ filter: /^\.\/kit\.js$/ }, () => ({ path: './kit.js', external: true }))
      build.onResolve({ filter: /^es-module-lexer$/ }, () => ({ path: join(lexer, 'dist/lexer.js') }))
    }}],
  })
  if (!output.success) throw new AggregateError(output.logs, 'Livwerk build failed')
  await copyFile(join(lexer, 'LICENSE'), join(dest, 'es-module-lexer.LICENSE'))
  await copyFile(join(site, 'node_modules/acorn/LICENSE'), join(dest, 'acorn.LICENSE'))
  await writeFile(join(dest, 'version.js'), 'export const version = ' + JSON.stringify(pkg.version) + '\n')
}

export async function browser(dest: string) {
  const assets = join(site, 'public/forge')
  const info = JSON.parse(await readFile(join(assets, 'version.json'), 'utf8'))
  const digest = (data: Uint8Array | string) => createHash('sha256').update(data).digest('hex')
  const wasm = await readFile(join(assets, 'forge.wasm'))
  const kit = await readFile(join(assets, 'kit.js'))
  const hash = digest((digest(wasm) + digest(kit)).toUpperCase()).slice(0, 12)
  if (pkg.version !== info.version || info.wasm !== wasm.length || info.kit !== kit.length || hash !== info.hash) {
    throw Error('Rebuild the matching Livwerk web kernel and kit before packaging')
  }
  await bundle(dest, join(dir, 'browser-worker.ts'), 'browser')
  await writeFile(join(dest, 'model.wasm'), wasm)
  await writeFile(join(dest, 'kit.js'), kit)
}

export async function notices(folder: string, platform: string) {
  const root = join(dir, '..')
  const wasm = platform === 'wasm'
  const targets: Record<string, string> = {
    'win32-x64': 'x86_64-pc-windows-msvc', 'linux-x64': 'x86_64-unknown-linux-gnu', wasm: 'wasm32-wasip1',
  }
  const target = targets[platform]
  if (!target) throw Error('Missing notice target: ' + platform)
  const crate = wasm ? 'forge-web' : 'livwerk-node'
  const tree = await Bun.$`cargo tree --frozen -p ${crate} --target ${target} -e normal --prefix none`.cwd(root).text()
  const metadata = await Bun.$`cargo metadata --frozen --format-version 1 --filter-platform ${target}`.cwd(root).json()
  const parts = new Map<string, string[]>()
  function add(name: string, text: string) {
    const body = text.trim()
    if (!body) throw Error('Empty notice for ' + name)
    if (!parts.has(body)) parts.set(body, [])
    parts.get(body)!.push(name)
  }
  const apache = await readFile(join(root, 'fonts/Apache-2.0.txt'), 'utf8')
  const packages = new Set(tree.trim().split(/\r?\n/).map(line => line.split(' (')[0]))
  if (!packages.has('engine-forge v' + pkg.version)) throw Error('Mismatched engine version')
  for (const id of [...packages].sort()) {
    const dep = metadata.packages.find((p: { name: string; version: string }) => p.name + ' v' + p.version === id)
    if (!dep) throw Error('Missing package metadata: ' + id)
    if (metadata.workspace_members.includes(dep.id)) continue
    const base = dirname(dep.manifest_path)
    const files = (await readdir(base)).filter(f => /^(license|unlicense|copying|copyright|notice)([._-]|$)/i.test(f))
    if (dep.name === 'fontdue') files.push('licenses/rust-lang/libm', 'licenses/xi-editor/xi-unicode')
    if (dep.name === 'basis-universal-sys') {
      const vendor = 'vendor/basis_universal/'
      for (const f of ['LICENSE', 'LICENSES/BSD.txt', 'LICENSES/Zlib.txt', 'OpenCL/license.txt', 'zstd/LICENSE']) files.push(vendor + f)
    }
    if (!files.length) {
      if (!dep.license?.includes('Apache-2.0')) throw Error('Missing license for ' + id)
      add(id, apache)
    }
    for (const file of files.sort()) add(id + ' / ' + file, await readFile(join(base, file), 'utf8'))
    if (dep.name === 'meshopt') {
      const header = await readFile(join(base, 'vendor/src/meshoptimizer.h'), 'utf8')
      const notice = header.match(/Copyright \(c\) [^]*?THE SOFTWARE\./)?.[0]
      if (!notice) throw Error('Missing meshoptimizer MIT notice')
      add('meshoptimizer', notice.replace(/^ \* ?/gm, ''))
    }
  }
  const fonts = await readFile(join(root, 'fonts/NOTICE'), 'utf8')
  add('DejaVu Sans (subset)', fonts.split('```')[1])
  add('Droid Sans Fallback (subset) — Digitized data copyright Google Corporation © 2006', apache)
rustc ${wasm ? ['+stable'] : []} --print sysroot`.cwd(root).text()).trim()
  await copyFile(join(sysroot, 'share/doc/rust/COPYRIGHT-library.html'), join(folder, 'COPYRIGHT-library.html'))
  const text = [...parts].map(([body, names]) => names.join('\n') + '\n\n' + body).join('\n\n---\n\n')
  const data = await readFile(join(root, 'assets/src/data/THIRD-PARTY-NOTICES'), 'utf8')
  if (!data.trim()) throw Error('Missing embedded data notices')
  await writeFile(join(folder, 'THIRD-PARTY-NOTICES'), data + '\n---\n\n' + text + '\n')
  return ['THIRD-PARTY-NOTICES', 'COPYRIGHT-library.html']
}

export async function buildMain() {
  await rm(dist, { recursive: true, force: true })
  await mkdir(dist)
  const entry = join(dist, 'graph.ts')
  await writeFile(entry, "export { Graph } from '../../site/app/forge/graph.ts'\nexport { init } from 'es-module-lexer'\n")
  await bundle(dist, entry, 'node')
  await rm(entry)
}

if (import.meta.main) {
  if (process.argv[2] === 'check') await platforms()
  await buildMain()
  if (process.argv[2] === 'check') for (const file of pkg.files) await stat(join(dir, file))
}
