import { init } from 'es-module-lexer'
import { diff } from './blocks'
import { Fault, Graph } from './graph'
import { Dead, Kernel } from './kernel'
import type { Work, Failure, FromWorker, Outcome, Spot, ToWorker } from './protocol'
import { mostKept } from './limits'
import { type KitFile, Realm } from './realm'
import { seal } from './seal'

const port = self as unknown as { postMessage: (message: unknown, move?: Transferable[]) => void; addEventListener: (type: 'message', on: (event: MessageEvent<ToWorker>) => void) => void }
const post = port.postMessage.bind(port)
const tick = performance.now.bind(performance)
const Channel = MessageChannel
const encoder = new TextEncoder()
const decoder = new TextDecoder()
const Reader = (self as unknown as { FileReaderSync?: new () => { readAsArrayBuffer(blob: Blob): ArrayBuffer } }).FileReaderSync
const reader = Reader && new Reader()
const ROOT = '/model/'
const OUT = '/out'

let module: WebAssembly.Module
let kit: KitFile
let kernel: Kernel
let realm: Realm
let graph: Graph | null = null
let run = 0
let stack = ''

const tell = (message: FromWorker, move: Transferable[] = []) => post(message, move)
const named = (text: string) => graph?.named(text) ?? text

const text = (error: unknown): string => {
  if (error instanceof Error) return named(String(error.stack || error))
  if (typeof error === 'object' && error !== null && typeof (error as { stack?: unknown }).stack === 'string') return named((error as { stack: string }).stack)
  return String(error)
}

const where = (rows: string): Spot | null => {
  for (const row of named(rows).split('\n')) {
    const m = /(?:\(|at (?:async )?)(\/model\/.+?):(\d+):(\d+)\)?$/.exec(row)
    if (m) {
      const path = m[1] as string
      const key = graph?.keys.find((k) => k.replace(/\s/g, encodeURIComponent) === path) ?? path
      return { file: key.slice(ROOT.length), line: Number(m[2]), column: Number(m[3]) }
    }
  }
  return null
}

const relative = (at: Spot | null): Spot | null => (at ? { ...at, file: at.file.startsWith(ROOT) ? at.file.slice(ROOT.length) : at.file } : null)

async function open(message: ToWorker & { type: 'open' }): Promise<void> {
  module = message.module
  const [file] = await Promise.all([import(/* @vite-ignore */ message.kit) as Promise<KitFile>, init()])
  kit = file
  tell({ type: 'opened' })
}

let video = false
let launched = 0
let parallel = false
function wake({ memory, mood, seed, shared, threads, tls }: ToWorker & { type: 'wake' }): void {
  const from = tick()
  parallel = !!shared
  if (seed && shared) new Uint8Array(shared.buffer).set(new Uint8Array(seed.buffer))
  realm = new Realm(kit, (level, line) => tell({ type: 'log', log: { run, level, text: line } }))
  kernel = new Kernel(
    module,
    {
      spawn: arg => {
        const id = ++launched + 2
        tell({ type: 'spawn', id, arg })
        return id
      },
      frame: data => {
        if (!video) return false
        tell({ type: 'frame', data }, [data.rgb])
        return true
      },
      scripts: code => realm.run(code),
      fault: (error) => (stack = text(error)),
      print: (fd, line) => {
        if (fd === 1) tell({ type: 'log', log: { run, level: 'log', text: line } })
      },
    },
    memory, shared, tls !== undefined,
  )
  if (tls !== undefined) kernel.tls = tls
  realm.kernel = kernel
  const ready = tick()
  if (memory) tell({ type: 'back', memory }, [memory])
  seal(named)
  if (mood.off !== null) realm.vars.off = mood.off
  const got = kernel.boot({ threads, entry: `${ROOT}main.livwerk.js`, out: OUT, draft: mood.draft, detail: mood.detail, vars: {} })
  if (got.err !== undefined) throw new Error(got.err)
  tell({ type: 'awake', version: got.ok.version, ms: { hydrate: ready - from, boot: tick() - ready } })
}

const settled = async (work: Promise<unknown>, begun: () => boolean): Promise<void> => {
  let done = false
  const channel = new Channel()
  const over = work.finally(() => (done = true))
  const idle = new Promise<never>((_, fail) => {
    let turns = 0
    channel.port1.onmessage = () => {
      if (done) return
      if (begun() && ++turns > 200) return fail(new Fault('endlessAwait'))
      channel.port2.postMessage(0)
    }
    channel.port2.postMessage(0)
  })
  try {
    await Promise.race([over, idle])
  } finally {
    channel.port1.close()
  }
}

async function script(ask: Work, lap: (name: string) => void): Promise<void> {
  tell({ type: 'stage', stage: 'link' })
  const entry = ROOT + ask.entry
  const first = kernel.start({ entry, render: ask.render, vars: ask.vars, check: ask.check, sketch: ask.sketch, preview: ask.preview, isolate: ask.isolate, reuse: ask.preview && !ask.check ? ask.reuse.filter(key => key.startsWith('batch:')) : undefined })
  if (first.err !== undefined) throw new Fault('raw', { text: first.err }, { file: ask.entry })
  if (ask.render === 'image') realm.initialize()
  graph = new Graph(kernel, entry, ask.invalid, undefined, ask.cold ? undefined : ask.scans)
  const root = graph.build(first.ok.key, first.ok.text)
  tell({ type: 'stage', stage: 'script' })
  let begun = false
  await realm.connect(graph.scope, () => { begun = true })
  lap('link')
  await settled(import(/* @vite-ignore */ graph.gate(root)), () => begun)
}

async function hunt(ask: Work): Promise<string | null> {
  let next = kernel.hunt({})
  while (next?.ask) {
    realm = new Realm(kit, () => undefined)
    realm.kernel = kernel
    Object.assign(realm.vars, ask.vars)
    if (kernel.boot({ threads: 1, entry: ROOT + ask.entry, out: OUT, draft: true, detail: null, vars: {}, gather: next.ask }).err !== undefined) return null
    let left: string | null = null
    try {
      await script({ ...ask, render: undefined, cold: true }, () => undefined)
      realm.run('end\n')
    } catch (error) {
      left = text(error)
    }
    next = kernel.hunt({ left, found: realm.run('gathered\n') })
  }
  return next?.told ?? null
}

const failed = (error: unknown): Failure => {
  const base = { vars: {}, at: null, hint: '', modules: graph?.keys.map((k) => k.slice(ROOT.length)) ?? [], crash: false }
  if (error instanceof Fault) return { ...base, key: error.key, vars: error.vars, at: relative(error.at) }
  if (error instanceof Dead) return { ...base, key: 'crash', vars: { text: kernel.panic.trim() || named(error.message) }, at: where(text(error.cause)), crash: true }
  const rows = text(error)
  if (error instanceof SyntaxError && !where(rows)) return { ...base, key: 'syntax', vars: { text: named(error.message) } }
  return { ...base, key: 'raw', vars: { text: rows }, at: where(rows) }
}

const clean = (message: string) => message.replaceAll(ROOT, '').replace(/ ?\((?:at|in library) [^()]*? line \d+[^()]*\)/g, '').replace(/^Error: /, '')

async function go(ask: Work): Promise<void> {
  run = ask.id
  video = ask.render === 'video'
  const from = tick()
  const ms: Record<string, number> = {}
  let mark = from
  const lap = (name: string) => {
    const now = tick()
    ms[name] = now - mark
    mark = now
  }
  let read = 0
  for (const [name, body] of ask.sources) {
    if (reader) kernel.disk.mount(ROOT + name, body.size, () => {
      read += body.size
      return new Uint8Array(reader.readAsArrayBuffer(body))
    })
    else {
      read += body.size
      kernel.disk.write(ROOT + name, new Uint8Array(await body.arrayBuffer()))
    }
  }
  lap('mount')
  Object.assign(realm.vars, ask.vars)
  if (ask.sketch || ask.bare) realm.sketch()
  const outcome: Outcome = { id: ask.id, glb: null, report: null, lines: {}, failure: null, ms }
  try {
    let bad: Failure | null = null
    try {
      await script(ask, lap)
    } catch (error) {
      bad = failed(error)
      stack = error instanceof Fault ? (error.vars.text ?? error.key) : text(error)
      if (bad.crash) throw error
    }
    lap('script')
    tell({ type: 'stage', stage: 'export' })
    if (!bad) stack = ''
    if (!bad && ask.isolate && ask.sketch) ms.skippedRoots = realm.narrow(ask.isolate)
    const code = kernel.finish(bad ? stack : null)
    outcome.report = JSON.parse(decoder.decode(kernel.disk.read(`${OUT}/report.json`) ?? encoder.encode('null'))) as Outcome['report']
    lap('export')
    outcome.lines = realm.places(where)
    if (ask.isolate) outcome.lines = Object.fromEntries(Object.entries(outcome.lines).filter(([id]) => id === ask.isolate))
    const said = outcome.report?.error as { code: string; msg: string; hint: string } | undefined
    if (bad && (bad.key !== 'raw' || !said)) outcome.failure = bad
    else if (said) outcome.failure = { ...(bad ?? failed(null)), key: 'raw', vars: { text: clean(said.msg), code: said.code }, hint: said.hint, at: bad?.at ?? where(stack) }
    if (outcome.failure && bad) {
      const told = await hunt(ask).catch(() => null), at = /^(?:\d+ problems\n)?(?:(\S+) )?line (\d+):/.exec(told ?? '')
      if (told) outcome.failure = { ...outcome.failure, key: 'raw', vars: { text: told }, hint: '', at: at ? { file: at[1] ?? ask.entry, line: Number(at[2]) } : outcome.failure.at }
    }
    if (!outcome.failure && (code !== 0 || !outcome.report)) throw new Error('Could not finish the build')
    if (!outcome.failure && ask.isolate) {
      const list = outcome.report?.objects as { id: string }[]
      if (list?.length !== 1 || list[0]?.id !== ask.isolate) throw new Error('Part not available. Return to the scene to select another part.')
    }
    ms.readBytes = read
    if (!outcome.failure) {
      if (ask.render === 'image') {
        const paths = outcome.report?.files
        outcome.media = []
        for (const path of Array.isArray(paths) ? paths : []) {
          if (typeof path !== 'string' || !path.startsWith(OUT + '/') || !path.endsWith('.png')) continue
          const bytes = kernel.disk.read(path)
          if (bytes) outcome.media.push({ name: path.slice(OUT.length + 1).replaceAll('/', '-'), type: 'image/png', bytes: bytes.slice().buffer })
        }
        if (!outcome.media.length) throw new Error('No PNG was produced. Use a relative render name.')
      }
      const batches = outcome.report?.batches
      if (ask.preview && !ask.check && Array.isArray(batches)) {
        const known = new Set(ask.reuse)
        outcome.split = true
        outcome.blocks = batches.map((key: string, i: number) => {
          if (known.has(key)) return { key }
          const bytes = kernel.disk.read(OUT + '/batch-' + i + '.glb')
          if (!bytes) throw new Error('Incomplete preview')
          return { key, bytes: take(bytes) }
        })
      } else {
        const glb = kernel.disk.read(OUT + '/model.glb')
        if (glb) {
          if (ask.preview) outcome.blocks = await diff(glb, ask.reuse).catch(() => undefined)
          if (!outcome.blocks || !ask.reuse.length) outcome.glb = take(glb)
        } else if (outcome.report?.tris && ask.render !== 'video') throw new Error('Missing model')
      }
    }
  } catch (error) {
    outcome.failure = failed(error)
  }
  lap('collect')
  ms.memory = Math.round(kernel.bytes / 1048576)
  const move = outcome.blocks?.flatMap(b => b.bytes ? [b.bytes] : []) ?? []
  ms.tasks = launched
  ms.reusedModules = graph?.reused ?? 0
  if (!outcome.failure) outcome.scans = graph?.fresh
  const transfer = outcome.glb ? [outcome.glb] : move
  for (const file of outcome.media ?? []) transfer.push(file.bytes)
  tell({ type: 'done', outcome }, transfer)
  const keep = !ask.cold && !outcome.failure && !kernel.dead && kernel.bytes <= mostKept
  const memory = keep && !parallel ? kernel.fork() : null
  tell({ type: 'kept', memory, tls: keep && parallel ? kernel.tls : undefined }, memory ? [memory] : [])
}

const take = (bytes: Uint8Array) => bytes.byteOffset === 0 && bytes.byteLength === bytes.buffer.byteLength ? bytes.buffer as ArrayBuffer : bytes.slice().buffer

const guarded = async (work: () => void | Promise<void>) => {
  try {
    await work()
  } catch (error) {
    tell({ type: 'broken', text: kernel?.panic || text(error) })
  }
}

port.addEventListener('message', ({ data }) => {
  if (data.type === 'open') void guarded(() => open(data))
  else if (data.type === 'wake') void guarded(() => wake(data))
  else void guarded(() => go(data.ask))
})
