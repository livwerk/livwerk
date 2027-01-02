import type { Outcome } from '~/forge/protocol'
import type { ForgeReport, ForgeVar } from '~/forge/types'
import { reported } from '~/forge/report'
import { Voice } from '~/forge/say'
import { examples, loadExample } from '../examples'
import type { Project } from '../project'

interface Chunk { name: string; length: number; bytes: number }
interface Index { source: string; size: number; chunks: Chunk[]; report: ForgeReport }
interface Sample { glb: ArrayBuffer; report: ForgeReport }

const SHOTS = ['living', 'hearth', 'parlour', 'table', 'terrace']
const even = (text: string) => text.replaceAll('\r\n', '\n')
const where = (id: string) => id === 'villa' ? '/villa-cache/' : `/samples/${id}/`
let last: { id: string; locale: string; sample: Sample } | undefined

function matches(a: Project['files'], b: Project['files']) {
  const keys = Object.keys(a)
  return keys.length === Object.keys(b).length && keys.every((key) => b[key] !== undefined && even(a[key]!) === even(b[key]))
}

async function sourceOf(files: Project['files']) {
  const json = JSON.stringify(Object.keys(files).filter((key) => /\.(m?js|ts|json|svg)$/.test(key)).sort().map((key) => [key, even(files[key]!)]))
  const digest = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(json))
  return Array.from(new Uint8Array(digest), (n) => n.toString(16).padStart(2, '0')).join('')
}

function usual(id: string, vars: Project['vars'], report: ForgeReport) {
  const own = new Map(report.params.map((p) => [p.name, p.default as ForgeVar]))
  return Object.entries(vars).every(([key, value]) => (id === 'villa' && key === 'shot' ? SHOTS.includes(String(value)) : own.has(key) && own.get(key) === value))
}

async function fetched(base: string, { chunks, size }: Index, signal: AbortSignal, progress: (n: number) => void) {
  let offset = 0, bytes = 0, done = 0
  const queue = chunks.map((c) => {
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
      const response = await fetch(base + part.name, { signal, cache: 'force-cache', priority: 'high' })
      if (!response.ok || !response.body) throw new Error('Scene download failed')
      const counted = response.body.pipeThrough(new TransformStream<Uint8Array<ArrayBuffer>, Uint8Array<ArrayBuffer>>({
        transform(chunk, to) {
          done += chunk.length
          progress(Math.min(1, done / bytes))
          to.enqueue(chunk)
        },
      }))
      const body = counted.pipeThrough(new DecompressionStream('gzip'), { signal }).getReader()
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
    }
  }
  await Promise.all([load(), load(), load()])
  signal.throwIfAborted()
  const head = new DataView(data.buffer)
  if (head.getUint32(0, true) !== 0x46546c67 || head.getUint32(8, true) !== size) throw new Error('Invalid scene')
  return data.buffer
}

export async function sampleOf(project: Project, named: string, locale: string, signal: AbortSignal, progress: (n: number) => void): Promise<Sample | null> {
  const id = named || (project.from?.startsWith('example:') ? project.from.slice(8) : '')
  const info = examples.find((e) => e.id === id)
  if (!info || info.world || project.entry !== info.entry) return null
  const files = { ...project.files }
  const original = await loadExample(id)
  signal.throwIfAborted()
  if (!original || !matches(files, original.files)) return null
  if (last?.id === id && last.locale === locale && last.sample.glb.byteLength) return usual(id, project.vars, last.sample.report) ? last.sample : null
  const answer = await fetch(where(id) + 'index.json', { signal, cache: 'no-cache', priority: 'high' })
  if (!answer.ok || !answer.headers.get('content-type')?.includes('json')) return null
  const index = await answer.json() as Index
  if (index.source !== await sourceOf(files)) return null
  const voice = new Voice()
  await voice.use(locale)
  signal.throwIfAborted()
  const report = reported({ report: index.report, lines: index.report.lines } as unknown as Outcome, Object.keys(files), voice.translate)!
  if (!usual(id, project.vars, report)) return null
  const sample = { glb: await fetched(where(id), index, signal, progress), report }
  last = { id, locale, sample }
  return sample
}
