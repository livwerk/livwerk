import { Voice } from '~/forge/say'
import type { Project } from '../project'
import type { ForgeReport } from '~/forge/types'

type Chunk = { name: string; length: number; bytes: number }
interface Index { chunks: Chunk[]; source: string; report: ForgeReport; size: number }
const base = '/villa-cache/'
interface Cached { files: Project['files']; glb: ArrayBuffer; report: ForgeReport }
const ready = new WeakMap<Project, Cached>()

function matches(a: Project['files'], b: Project['files']) {
  const keys = Object.keys(a)
  return keys.length === Object.keys(b).length && keys.every(key => a[key] === b[key])
}

async function sourceId(files: Project['files']) {
  const json = JSON.stringify(Object.keys(files).sort().map(key => [key, files[key]!.replaceAll('\r\n', '\n')]))
  const digest = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(json))
  return Array.from(new Uint8Array(digest), n => n.toString(16).padStart(2, '0')).join('')
}

export async function villaCache(project: Project, signal: AbortSignal, progress: (n: number) => void) {
  signal.throwIfAborted()
  if (project.entry !== 'main.livwerk.js' || Object.keys(project.vars).some(key => key !== 'shot')) return null
  if (project.vars.shot !== undefined && !['living', 'hearth', 'parlour', 'table', 'terrace'].includes(String(project.vars.shot))) return null
  const hit = ready.get(project)
  if (hit) {
    if (!matches(project.files, hit.files)) return null
    if (hit.glb.byteLength) return { glb: hit.glb, report: hit.report }
  }
  const files = { ...project.files }
  const index = await fetch(base + 'index.json', { signal })
  if (!index.ok) return null
  const { source, chunks, size, report } = await index.json() as Index
  if (source !== await sourceId(files)) return null
  signal.throwIfAborted()
  const voice = new Voice()
  await voice.use('en')
  report.warnings = report.warnings.map(voice.translate)
  for (const i of report.issues) {
    if (i.who) i.who = i.who.replace(/ 的 (\d+) 个零件/g, ' · $1 parts').replaceAll('、', ', ')
  }
  signal.throwIfAborted()
  let offset = 0, bytes = 0, done = 0
  const queue = chunks.map(c => {
    if (!/^[0-9a-f]{24}\.bin$/.test(c.name) || !Number.isSafeInteger(c.length) || c.length <= 0) throw new Error('Invalid scene chunk')
    const at = offset
    offset += c.length
    bytes += c.bytes
    return { ...c, at }
  })
  if (offset !== size || size < 28 || size > 2 ** 31) throw new Error('Invalid scene size')
  const data = new Uint8Array(size)
  async function load() {
    while (queue.length) {
      const part = queue.shift()!
      signal.throwIfAborted()
      const response = await fetch(base + part.name, { signal, cache: 'force-cache' })
      if (!response.ok || !response.body) throw new Error('Scene download failed')
      const body = response.body.pipeThrough(new DecompressionStream('gzip'), { signal }).getReader()
      let n = 0
      while (true) {
        const chunk = await body.read()
        signal.throwIfAborted()
        if (chunk.done) break
        if (n + chunk.value.length > part.length) throw new Error('Oversized scene block')
        data.set(chunk.value, part.at + n)
        n += chunk.value.length
      }
      if (n !== part.length) throw new Error('Incomplete scene download')
      done += part.bytes
      progress(done / bytes)
    }
  }
  await Promise.all([load(), load(), load()])
  signal.throwIfAborted()
  const head = new DataView(data.buffer)
  if (head.getUint32(0, true) !== 0x46546c67 || head.getUint32(8, true) !== size) throw new Error('Invalid scene')
  ready.set(project, { files, glb: data.buffer, report })
  return { glb: data.buffer, report }
}
