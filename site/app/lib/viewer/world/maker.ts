import { download } from '~/forge/fetch'
import { Sources } from '~/forge/sources'
import type { FromBuilder, ToBuilder } from '~/forge/builder'
import type { ForgeVar } from '~/forge/types'
import { type At, type KindInfo, type TileInfo, type WorldFile, type WorldIndex, keyOf } from './format'
import type { Source } from './source'

export interface Recipe { files: Record<string, string>; entry: string; vars: Record<string, ForgeVar> }

interface Plan { name: string; size: number; cell: number; step: number; top: number; seed: number; sea?: number; start?: { eye?: [number, number, number]; look?: [number, number, number] }; near: string[]; texture: number; boxes: [number, number, number, number, number][] }
interface Named { err: number; tris: number; files: string[]; of?: string }
interface Batch { tiles: (Omit<TileInfo, 'uses'> & { empty?: boolean })[]; lack: string[]; kinds: Record<string, { mark: string; wide: number; high: number; inside: boolean; sway: boolean; lods: Named[]; moves: Named[] }>; files: [string, number, number, string | null][]; ms: number[] }

const FINE = 640, JOBS = Math.min(4, Math.max(2, (navigator.hardwareConcurrency >> 1) - 1))

class Hand {
  private worker = new Worker(new URL('../../../forge/builder.ts', import.meta.url), { type: 'module' })
  private asks = new Map<number, { done: (a: FromBuilder & { type: 'answer' }) => void; fail: (e: Error) => void }>()
  private count = 0
  private begun: Promise<void>

  constructor(start: Omit<ToBuilder & { type: 'start' }, 'type'>) {
    this.begun = new Promise((done, fail) => {
      const stop = (e: Error) => {
        fail(e)
        for (const a of this.asks.values()) a.fail(e)
        this.asks.clear()
      }
      this.worker.onerror = e => { e.preventDefault(); stop(new Error(e.message || 'World builder failed')) }
      this.worker.onmessage = ({ data }: MessageEvent<FromBuilder>) => {
        if (data.type === 'started') return done()
        if (data.type === 'broken') return stop(new Error(data.text))
        const ask = this.asks.get(data.id)
        this.asks.delete(data.id)
        if (data.err !== undefined) ask?.fail(new Error(data.err))
        else ask?.done(data)
      }
    })
    this.begun.catch(() => undefined)
    this.worker.postMessage({ type: 'start', ...start } satisfies ToBuilder)
  }

  async ask(ask: object, more: { give?: { name: string; bytes: ArrayBuffer }; want?: string } = {}) {
    await this.begun
    return new Promise<FromBuilder & { type: 'answer' }>((done, fail) => {
      const id = ++this.count
      this.asks.set(id, { done, fail })
      this.worker.postMessage({ type: 'ask', id, ask, ...more } satisfies ToBuilder, more.give ? [more.give.bytes] : [])
    })
  }

  close() {
    this.worker.terminate()
    for (const a of this.asks.values()) a.fail(new DOMException('Closed', 'AbortError'))
  }
}

export class RecipeSource implements Source {
  private start?: Omit<ToBuilder & { type: 'start' }, 'type' | 'world'>
  private hand?: Hand
  private file?: WorldFile
  private opening?: Promise<WorldFile>
  private index_?: WorldIndex
  private shared = new Map<string, ArrayBuffer>()
  private jobs = new Set<string>()
  private running: Hand[] = []
  private queue = new Set<string>()
  private rough = new Set<string>()
  private fine = new Set<string>()
  private used = new Map<string, Set<string>>()
  private stale = new Set<string>()
  private rush = new Set<string>()
  readonly took = new Map<string, number[]>()
  private lacking = new Map<string, Set<string>>()
  private line: { at: At; done: (b: ArrayBuffer) => void; fail: (e: unknown) => void; signal?: AbortSignal }[] = []
  private busy = false
  private closed = false
  renew?: (key: string) => Promise<void>
  rank?: (key: string) => number
  trouble?: (error: unknown) => void

  constructor(private recipe: Recipe, private base = '/forge/') {}

  get left() { return this.rough.size + this.queue.size + this.fine.size + this.running.length }

  get stage() { return this.sights ? 'near' as const : this.queue.size ? 'filling' as const : 'finish' as const }

  private first(keys: Iterable<string>) {
    let best: string | undefined, far = Infinity
    for (const k of keys) {
      const d = this.rank?.(k) ?? 0
      if (d < far) [best, far] = [k, d]
    }
    return [best, far] as const
  }

  attach(index: WorldIndex) {
    this.index_ = index
  }

  index() {
    return this.opening ??= this.begin()
  }

  private async begin() {
    const [engine, sources] = await Promise.all([download(this.base, () => undefined), new Sources().update({ ...this.recipe.files }, () => true)])
    this.start = { module: engine.module, shared: engine.threads > 1, kit: engine.kit, sources: sources!.sources, invalid: sources!.invalid, entry: this.recipe.entry, vars: this.recipe.vars }
    if (this.closed) throw new DOMException('Closed', 'AbortError')
    this.hand = new Hand({ ...this.start, world: { export: true } })
    const plan = (await this.hand.ask({ op: 'open' })).ok as Plan
    const tiles = plan.boxes.map(([l, i, j, lo, hi]): TileInfo => {
      const S = plan.cell * 2 ** l, x = -(i * S - plan.size / 2), z = j * S - plan.size / 2
      return { at: [l, i, j], file: keyOf([l, i, j]), mark: '', bytes: 0, gpu: 3e5, tris: 0, draws: 1, err: l ? S / FINE : 0, origin: [x - S / 2, 0, z + S / 2], box: [x - S, lo, z, x, hi, z + S], uses: [], kinds: {} }
    })
    const { boxes: _, texture: __, near, ...world } = plan
    this.texture = plan.texture
    this.sights = near.length
    for (const kind of near) {
      this.jobs.add(kind)
      this.rough.add(kind)
    }
    queueMicrotask(() => this.next())
    return this.file = { format: 'livwerk-world', version: 1, source: '', world, files: [], kinds: {}, tiles }
  }

  private texture = 512
  private sights = 0

  async read(name: string, signal?: AbortSignal) {
    const held = this.shared.get(name)
    if (held) return held.slice(0)
    const node = this.index_?.nodes.get(name)
    if (!node) throw new Error('No such world file: ' + name)
    return new Promise<ArrayBuffer>((done, fail) => {
      this.line[this.rush.delete(name) ? 'unshift' : 'push']({ at: node.info.at, done, fail, signal })
      void this.work()
    })
  }

  private async work() {
    if (this.busy || this.closed) return
    this.busy = true
    while (this.line.length && !this.closed) {
      const next = this.line.shift()!
      if (next.signal?.aborted) {
        next.fail(new DOMException('No longer needed', 'AbortError'))
        continue
      }
      try { next.done(await this.build(next.at)) } catch (e) { next.fail(e) }
    }
    this.busy = false
    const [key] = this.first(this.stale)
    if (key === undefined || this.closed) return
    this.stale.delete(key)
    await this.renew?.(key)
    void this.work()
  }

  private async build(at: At) {
    const from = performance.now(), { ok, files } = await this.hand!.ask({ op: 'tiles', tiles: [at] }), got = ok as Batch, key = keyOf(at), info = got.tiles[0]!
    let own = new ArrayBuffer(0)
    for (const [name, bytes] of files) {
      if (name.startsWith('t/')) own = bytes
      else this.shared.set(name, bytes)
    }
    this.took.set(key, [Math.round(performance.now() - from), ...got.ms])
    console.info('TOOK tile ' + key + ' ' + this.took.get(key) + ' at ' + Math.round(performance.now()) + ' lack ' + got.lack.join())
    this.stale.delete(key)
    this.learn(got)
    if (!info.empty) this.index_!.update(key, { ...info, file: key, uses: [] })
    for (const kind of Object.keys(info.kinds ?? {})) this.used.set(kind, (this.used.get(kind) ?? new Set<string>()).add(key))
    for (const kind of got.lack) {
      const on = this.lacking.get(kind) ?? new Set<string>()
      this.lacking.set(kind, on.add(key))
      this.make(kind)
    }
    return own
  }

  private learn({ kinds, files }: Batch) {
    const index = this.index_!, file = this.file!, at = new Map(file.files.map((f, i) => [f[0], i]))
    for (const [name, bytes, gpu, small] of files) if (!at.has(name)) {
      at.set(name, file.files.length)
      file.files.push(small ? [name, bytes, gpu, small] : [name, bytes, gpu])
      index.files.set(name, { bytes, gpu, small: small ?? undefined })
    }
    const ids = (l: Named) => ({ ...l, files: l.files.map(f => at.get(f)!) })
    for (const [name, k] of Object.entries(kinds)) file.kinds[name] = { mark: k.mark, wide: k.wide, high: k.high, inside: k.inside, sway: k.sway, lods: k.lods.map(ids), moves: k.moves.map(m => ({ ...ids(m), of: m.of! })) } satisfies KindInfo
  }

  private make(kind: string) {
    if (this.jobs.has(kind)) return
    this.jobs.add(kind)
    this.queue.add(kind)
    queueMicrotask(() => this.next())
  }

  private next() {
    while (!this.closed && this.running.length < JOBS) {
      const from = [this.rough, this.queue, this.fine].find(s => s.size)
      if (!from) return
      let [pick] = from as Set<string>, near = Infinity
      if (from !== this.rough) for (const kind of from) {
        const far = this.first(this.lacking.get(kind) ?? this.used.get(kind) ?? [])[1]
        if (far < near) [pick, near] = [kind, far]
      }
      from.delete(pick!)
      this.job(pick!, from === this.rough).catch(e => {
        if (this.closed) return
        console.warn('World kind ' + pick, e)
        this.trouble?.(e)
      })
    }
  }

  private async job(kind: string, quick: boolean) {
    const from = performance.now(), hand = new Hand({ ...this.start!, quick, world: { job: { world: this.file!.world.name, kind } } })
    this.running.push(hand)
    try {
      const { files } = await hand.ask({ op: 'job', texture: Math.min(512, this.texture) }, { want: 'kind.bin' })
      await this.hand!.ask({ op: 'kind', name: kind }, { give: { name: 'kind.bin', bytes: files[0]![1] } })
      this.took.set(kind, [Math.round(performance.now() - from)])
      console.info('TOOK kind ' + kind + (quick ? ' quick ' : ' ') + Math.round(performance.now() - from) + ' at ' + Math.round(performance.now()))
      if (quick) this.fine.add(kind)
    } finally {
      if (quick) this.sights--
      hand.close()
      this.running = this.running.filter(h => h !== hand)
      this.next()
    }
    for (const key of [...this.lacking.get(kind) ?? [], ...this.used.get(kind) ?? []]) {
      if (!quick) this.stale.add(key)
      else if (!this.rush.has(key)) {
        this.rush.add(key)
        void this.renew?.(key)
      }
    }
    this.lacking.delete(kind)
    if (!this.closed) void this.work()
  }

  dispose() {
    this.closed = true
    this.hand?.close()
    for (const h of this.running) h.close()
    for (const l of this.line) l.fail(new DOMException('Closed', 'AbortError'))
    this.queue.clear()
    this.stale.clear()
    this.shared.clear()
  }
}
