import type { Outcome } from '~/forge/protocol'
import type { ForgeReport } from '~/forge/types'
import { reported } from '~/forge/report'
import { Voice } from '~/forge/say'
import { examples } from '../examples'
import type { Project } from '../project'

interface Index { source: string; size: number; chunks: { name: string; length: number; bytes: number }[]; report: ForgeReport; glb?: ArrayBuffer }

const SHOTS = ['living', 'hearth', 'parlour', 'table', 'terrace']
const known = new Map<string, Index | null>()

async function sourceOf(files: Project['files']) {
  const json = JSON.stringify(Object.keys(files).filter((key) => /\.(m?js|ts|json|svg)$/.test(key) && !key.endsWith('package.json')).map((key) => files[key]!.replaceAll('\r\n', '\n')).sort())
  const digest = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(json))
  return Array.from(new Uint8Array(digest), (n) => n.toString(16).padStart(2, '0')).join('')
}

async function indexOf(base: string, files: string[], locale: string, signal: AbortSignal) {
  const answer = await fetch(base + 'index.json', { signal, cache: 'no-cache', priority: 'high' })
  if (!answer.ok || !answer.headers.get('content-type')?.includes('json')) return null
  const index = await answer.json() as Index, voice = new Voice()
  await voice.use(locale)
  return { ...index, report: reported({ report: index.report, lines: index.report.lines } as unknown as Outcome, files, voice.translate)! }
}

async function modelOf(base: string, { chunks, size }: Index, signal: AbortSignal, progress: (n: number) => void) {
  const data = new Uint8Array(size), all = chunks.reduce((n, c) => n + c.bytes, 0)
  let end = 0, done = 0
  await Promise.all(chunks.map(async (chunk) => {
    const at = end
    end += chunk.length
    const answer = await fetch(base + chunk.name, { signal, cache: 'force-cache', priority: 'high' })
    if (!answer.ok || !answer.body) throw new Error('Model download failed')
    const counted = new TransformStream<Uint8Array<ArrayBuffer>, Uint8Array<ArrayBuffer>>({
      transform(part, to) {
        progress((done += part.length) / all)
        to.enqueue(part)
      },
    })
    data.set(new Uint8Array(await new Response(answer.body.pipeThrough(counted).pipeThrough(new DecompressionStream('gzip'))).arrayBuffer()), at)
  }))
  return data.buffer
}

export async function sampleOf(project: Project, villa: boolean, locale: string, signal: AbortSignal, progress: (n: number) => void) {
  const id = villa ? 'villa' : project.from?.replace(/^example:/, '') ?? '', info = examples.find((e) => e.id === id)
  if (!info || info.world || project.entry !== info.entry) return null
  const base = villa ? '/villa-cache/' : `/samples/${id}/`
  if (!known.has(id)) known.set(id, await indexOf(base, Object.keys(project.files), locale, signal))
  const index = known.get(id)
  if (!index || index.source !== await sourceOf(project.files)) return null
  const own = (key: string, value: unknown) => villa && key === 'shot' ? SHOTS.includes(String(value)) : index.report.params.some((p) => p.name === key && p.default === value)
  if (!Object.entries(project.vars).every(([key, value]) => own(key, value))) return null
  if (!index.glb?.byteLength) {
    for (const other of known.values()) if (other) other.glb = undefined
    index.glb = await modelOf(base, index, signal, progress)
  }
  return { glb: index.glb, report: index.report }
}
