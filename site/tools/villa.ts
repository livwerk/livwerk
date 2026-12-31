import { createHash } from 'node:crypto'
import { gzipSync } from 'node:zlib'
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const root = join(import.meta.dir, '..')
const project = join(root, 'examples/villa')
const base = join(root, 'public/villa-cache')
const output = process.argv[2] ?? join(root, '.nuxt/villa')
if (!process.argv[2]) {
  const run = Bun.spawnSync([process.env.LIVWERK_CLI || 'livwerk', 'run', join(project, 'main.livwerk.js'), '--out', output, '--no-sheet', '--render', 'none'], { stdout: 'inherit', stderr: 'inherit' })
  if (run.exitCode !== 0) throw new Error('Villa generation failed')
}
const files = readdirSync(project, { recursive: true, encoding: 'utf8' }).filter(f => f.endsWith('.js')).map(f => f.replaceAll('\\', '/')).sort()
const text = JSON.stringify(files.map(f => [f, readFileSync(join(project, f), 'utf8').replaceAll('\r\n', '\n')]))
const source = createHash('sha256').update(text).digest('hex')
const model = readFileSync(join(output, 'model.glb'))
const raw = JSON.parse(readFileSync(join(output, 'report.json'), 'utf8'))
if (!raw.ok || !raw.tris || model.readUInt32LE(8) !== model.length) throw new Error('Incomplete villa output')
const lines: Record<string, { file: string; line: number }> = {}
for (const file of files) {
  readFileSync(join(project, file), 'utf8').split('\n').forEach((s, i) => {
    for (const match of s.matchAll(/\w+\("([a-zA-Z][a-zA-Z0-9]+)"/g)) lines[match[1]!] ??= { file, line: i + 1 }
  })
}
const objects = raw.objects.map(({id, size, tris}: {id: string; size: number[]; tris: number}) => {
  const parent = id.split('.')[0]!.replace(/#\d+$/, '')
  if (lines[parent]) lines[id] = lines[parent]!
  return {id, size, tris}
})
const report = { objects, size: raw.size, tris: raw.tris, params: raw.params, lines, issues: raw.issues.filter((i: { kind?: string }) => i.kind).map(({kind,who,with: other}: {kind:string;who:string;with?:string}) => ({ kind: ({ '悬空':'Floating', '穿模':'Overlap', '碎片':'Disconnected', '贴图拉伸':'Stretched UVs' } as Record<string,string>)[kind] ?? kind, who, with: other })), warnings: raw.warnings }
mkdirSync(base, {recursive:true})
const chunks = []
const step = 8 * 1024 * 1024
for (let i = 0; i < model.length; i += step) {
  const part = model.subarray(i, i + step)
  const data = gzipSync(part, {level: 5})
  const name = createHash('sha256').update(data).digest('hex').slice(0, 24) + '.bin'
  writeFileSync(join(base, name), data)
  chunks.push({name, length: part.length, bytes: data.length})
}
writeFileSync(join(base, 'index.json'), JSON.stringify({source, chunks, report, size:model.length}))
console.log(model.length, chunks.length, chunks.reduce((n, c) => n + c.bytes, 0), raw.tris)
