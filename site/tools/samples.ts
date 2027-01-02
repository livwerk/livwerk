import { createHash } from 'node:crypto'
import { gzipSync } from 'node:zlib'
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs'
import { basename, join } from 'node:path'
import { fileURLToPath } from 'node:url'

type Json = Record<string, any>
const root = fileURLToPath(new URL('..', import.meta.url))
const STEP = 8 * 1024 * 1024
const KEEP = ['tris', 'size', 'params', 'issues', 'warnings', 'parts', 'note', 'budget', 'style', 'film']
const home = (id: string) => join(root, 'examples', id)
const even = (path: string) => readFileSync(path, 'utf8').replaceAll('\r\n', '\n')

const sheets = () => readdirSync(join(root, 'examples')).filter((id) => existsSync(join(home(id), 'example.json'))).map((id): [string, Json] => [id, JSON.parse(readFileSync(join(home(id), 'example.json'), 'utf8'))])
export const ids = () => sheets().filter(([, s]) => !s.world && !s.hidden).map(([id]) => id)
export const hidden = () => sheets().filter(([, s]) => s.hidden).map(([id]) => id)
export const outdated = () => ids().filter((id) => held(id)?.source !== sourceOf(id))
export const place = (id: string) => join(root, 'public', id === 'villa' ? 'villa-cache' : 'samples/' + id)

function sources(id: string): [string, string][] {
  const read = (dir: string, into = '') => readdirSync(dir, { recursive: true, encoding: 'utf8' }).filter((f) => /\.(m?js|ts|json|svg)$/.test(f) && !/^(package|example)\.json$/.test(basename(f))).map((f): [string, string] => [into + f.replaceAll('\\', '/'), even(join(dir, f))])
  const sheet = join(home(id), 'package.json'), spaces: string[] = existsSync(sheet) ? JSON.parse(readFileSync(sheet, 'utf8')).workspaces ?? [] : []
  return [...read(home(id)), ...spaces.filter((w) => w.startsWith('../')).flatMap((w) => read(join(home(id), w.replace('*', '')), 'packages/' + (w.endsWith('*') ? '' : basename(w) + '/')))]
}

export function sourceOf(id: string) {
  return createHash('sha256').update(JSON.stringify(sources(id).map(([, text]) => text).sort())).digest('hex')
}

export function held(id: string): Json | null {
  try {
    const index = JSON.parse(readFileSync(join(place(id), 'index.json'), 'utf8'))
    return index.chunks.every((c: Json) => existsSync(join(place(id), c.name))) ? index : null
  } catch {
    return null
  }
}

function linesOf(id: string, view: Json, known: Record<string, string>, objects: Json[]) {
  const files = sources(id).map(([name]) => name), lines: Json = {}
  const spot = (site?: string) => {
    const m = /^(.*):(\d+)$/.exec(site ?? '')
    const found = m ? files.filter((f) => `/${id}/${f}`.endsWith('/' + m[1])) : []
    return found.length === 1 ? { file: found[0]!, line: Number(m![2]) } : undefined
  }
  const named = new Map<string, string>((view.pick ?? []).map(([name, object]: string[]) => [object, name]))
  for (const { id: object } of objects) {
    let name = named.get(object) ?? object
    while (name) {
      const at = spot(known[name])
      if (at) {
        lines[object] = at
        break
      }
      name = name.slice(0, Math.max(0, name.lastIndexOf('.')))
    }
  }
  return lines
}

export function make(id: string, cli: string, kernel: string, from?: string) {
  const out = from ?? join(root, '.nuxt/samples', id), entry = JSON.parse(readFileSync(join(home(id), 'example.json'), 'utf8')).entry
  if (!from) {
    const run = Bun.spawnSync([cli, 'run', join(home(id), entry), '--out', out, '--no-sheet', '--render', 'none', '--pack', '--quiet'], { stdout: 'inherit', stderr: 'inherit' })
    if (run.exitCode) throw new Error(`${id}: generation failed`)
  }
  const model = readFileSync(join(out, 'model.glb')), raw = JSON.parse(readFileSync(join(out, 'report.json'), 'utf8'))
  if (!raw.ok || !raw.tris || model.readUInt32LE(8) !== model.length) throw new Error(`${id}: incomplete output`)
  const view = JSON.parse(model.toString('utf8', 20, 20 + model.readUInt32LE(12))).asset.extras?.livwerk?.view ?? {}
  const report: Json = Object.fromEntries(KEEP.filter((key) => raw[key] !== undefined).map((key) => [key, raw[key]]))
  report.objects = raw.objects.map(({ id, size, tris, instances, problems }: Json) => ({ id, size, tris, instances, problems: problems?.length ? problems : undefined }))
  report.lines = linesOf(id, view, raw.lines ?? {}, raw.objects)
  const base = place(id)
  for (const name of existsSync(base) ? readdirSync(base) : []) rmSync(join(base, name))
  mkdirSync(base, { recursive: true })
  const chunks: Json[] = []
  for (let i = 0; i < model.length; i += STEP) {
    const part = model.subarray(i, i + STEP), data = gzipSync(part, { level: 6 })
    const name = createHash('sha256').update(data).digest('hex').slice(0, 24) + '.bin'
    writeFileSync(join(base, name), data)
    chunks.push({ name, length: part.length, bytes: data.length })
  }
  const index = JSON.stringify({ source: sourceOf(id), kernel, size: model.length, chunks, report })
  writeFileSync(join(base, 'index.json'), index)
  if (!from) rmSync(out, { recursive: true, force: true })
  return { bytes: chunks.reduce((n, c) => n + c.bytes, 0), index: index.length, tris: raw.tris as number }
}

export const kernelOf = (cli: string) => {
  const told = Bun.spawnSync([cli, 'version', '--json']).stdout.toString()
  return createHash('sha256').update(told).update(readFileSync(Bun.which(cli) ?? cli)).digest('hex').slice(0, 16)
}

if (import.meta.main) {
  const cli = process.env.LIVWERK_CLI || 'livwerk', kernel = kernelOf(cli), args = process.argv.slice(2)
  const want = args.filter((a) => !a.startsWith('--')), force = args.includes('--force')
  let all = 0
  for (const id of want.length ? want : ids().filter((id) => id !== 'villa' || !args.includes('--no-villa'))) {
    const old = held(id)
    if (!force && old?.source === sourceOf(id) && old.kernel === kernel) {
      console.log(id, 'is current')
      continue
    }
    const from = performance.now(), made = make(id, cli, kernel)
    all += made.bytes
    console.log(id.padEnd(20), `${(made.bytes / 1e6).toFixed(2)} MB`, `${made.tris} triangles`, `${((performance.now() - from) / 1000).toFixed(1)} s`)
  }
  console.log(`${(all / 1e6).toFixed(1)} MB written`)
}
