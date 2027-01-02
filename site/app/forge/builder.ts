import { init } from 'es-module-lexer'
import { sharedMemory } from './fetch'
import { Graph } from './graph'
import { Kernel } from './kernel'
import type { Ask } from './protocol'
import { type KitFile, Realm } from './realm'
import { seal } from './seal'
import type { ForgeVar } from './types'

export type ToBuilder =
  | { type: 'start'; module: WebAssembly.Module; shared: boolean; kit: string; sources: [string, Blob][]; invalid: Ask['invalid']; entry: string; vars: Record<string, ForgeVar>; quick?: boolean; world: object }
  | { type: 'ask'; id: number; ask: object; give?: { name: string; bytes: ArrayBuffer }; want?: string }
export type FromBuilder =
  | { type: 'started' }
  | { type: 'answer'; id: number; ok?: unknown; err?: string; files: [string, ArrayBuffer][] }
  | { type: 'broken'; text: string }

const port = self as unknown as { postMessage: (message: FromBuilder, move?: Transferable[]) => void; addEventListener: (type: 'message', on: (event: MessageEvent<ToBuilder>) => void) => void }
const post = port.postMessage.bind(port)
const ROOT = '/model/', OUT = '/out/'

let kernel: Kernel
let graph: Graph | undefined
let stack = ''
const sent = new Set<string>()
const text = (error: unknown) => graph?.named(error instanceof Error ? String(error.stack || error) : String(error)) ?? String(error)

async function start(m: ToBuilder & { type: 'start' }) {
  const [file] = await Promise.all([import(/* @vite-ignore */ m.kit) as Promise<KitFile>, init()])
  const files = await Promise.all(m.sources.map(async ([name, body]) => [name, new Uint8Array(await body.arrayBuffer())] as const))
  const realm = new Realm(file, () => undefined)
  kernel = new Kernel(m.module, { scripts: realm.run, fault: error => (stack = text(error)), print: () => undefined }, null, m.shared ? sharedMemory() : undefined)
  realm.kernel = kernel
  seal(t => graph?.named(t) ?? t)
  const got = kernel.boot({ threads: 1, entry: ROOT + m.entry, out: '/out', draft: !!m.quick, detail: null, vars: m.vars })
  if (got.err !== undefined) throw new Error(got.err)
  for (const [name, bytes] of files) kernel.disk.write(ROOT + name, bytes)
  Object.assign(realm.vars, m.vars)
  const first = kernel.start({ entry: ROOT + m.entry, vars: m.vars, preview: false, sketch: !!m.quick, check: false, world: m.world })
  if (first.err !== undefined) throw new Error(first.err)
  graph = new Graph(kernel, ROOT + m.entry, m.invalid)
  const root = graph.build(first.ok.key, first.ok.text)
  await realm.connect(graph.scope, () => undefined)
  await import(/* @vite-ignore */ graph.gate(root))
  post({ type: 'started' })
}

function fresh(want: string | undefined) {
  const out: [string, ArrayBuffer][] = []
  const take = (name: string) => {
    const bytes = kernel.disk.read(OUT + name)
    if (bytes) out.push([name, bytes.slice().buffer])
  }
  if (want) take(want)
  else for (const folder of ['t', 's']) for (const name of kernel.disk.names(OUT + folder)) {
    const path = folder + '/' + name
    if (folder === 's' && sent.has(path)) continue
    sent.add(path)
    take(path)
    if (folder === 't') kernel.disk.remove(OUT + path)
  }
  return out
}

function answer(m: ToBuilder & { type: 'ask' }) {
  stack = ''
  if (m.give) kernel.disk.write(OUT + m.give.name, new Uint8Array(m.give.bytes))
  const got = kernel.world(m.ask)
  const files = got.err === undefined ? fresh(m.want) : []
  post({ type: 'answer', id: m.id, ok: got.ok, err: got.err === undefined ? undefined : got.err || stack, files }, files.map(f => f[1]))
}

port.addEventListener('message', async ({ data }) => {
  try {
    if (data.type === 'start') await start(data)
    else answer(data)
  } catch (error) { post({ type: 'broken', text: kernel?.panic || text(error) }) }
})
