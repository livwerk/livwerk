import { Voice } from '~/forge/say'
import type { Project } from '../project'
import type { ForgeReport } from '~/forge/types'

type Chunk = { name: string; length: number; bytes: number }
interface Index { chunks: Chunk[]; source: string; report: ForgeReport; size: number }
const base = '/villa-cache/'

async function sourceId(files: Project['files']) {
  const json = JSON.stringify(Object.keys(files).sort().map(key => [key, files[key]!.replaceAll('\r\n', '\n')]))
  const digest = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(json))
  return Array.from(new Uint8Array(digest), n => n.toString(16).padStart(2, '0')).join('')
}

export async function villaCache(project: Project, signal: AbortSignal, progress: (n: number) => void) {
  if (project.entry !== 'main.livwerk.js' || Object.keys(project.vars).some(key => key !== 'shot')) return null
  const index = await fetch(base + 'index.json', {signal})
  if (!index.ok) throw new Error('The full scene cache is unavailable.')
  const {source, chunks, size, report} = await index.json() as Index
  if (source !== await sourceId(project.files)) return null
  const voice = new Voice()
  await voice.use('en')
  report.warnings = report.warnings.map(voice.translate)
  for (const i of report.issues) {
    if (i.who) i.who = i.who.replace(/ 的 (\d+) 个零件/g, ' · $1 parts').replaceAll('、', ', ')
  }
  const data = new Uint8Array(size)
  let offset = 0, bytes = 0, done = 0
  const queue = chunks.map(c => {
    const at = offset
    offset += c.length
    bytes += c.bytes
    return { ...c, at }
  })
  if (offset !== size) throw new Error('Invalid scene size')
  async function load() {
    while (queue.length) {
      const part = queue.shift()!
      const response = await fetch(base + part.name, {signal, cache:'force-cache'})
      if (!response.ok || !response.body) throw new Error('Scene download failed')
      const body = response.body.pipeThrough(new DecompressionStream('gzip'))
      const block = await new Response(body).arrayBuffer()
      if (block.byteLength !== part.length) throw new Error('Incomplete scene download')
      data.set(new Uint8Array(block), part.at)
      done += part.bytes
      progress(done / bytes)
    }
  }
  await Promise.all([load(), load(), load()])
  return {glb: data.buffer, report}
}
