import { Cache } from './cache'
import { explain } from './explain'
import { DownloadError, declarations, download, sharedMemory } from './fetch'
import type { Ask, FromWorker, Mood, ToWorker } from './protocol'
import { reported } from './report'
import { type Key, Voice } from './say'
import { Sources } from './sources'
import { Movie } from './movie'
import { Pool } from './pool'
import { Frame } from './transfer'
import type { CreateForge, ForgeLog, ForgeRuntime, ForgeStatus, RunRequest, RunResult } from './types'

interface Slot { worker: Worker; pool?: Pool; opened: boolean; woken: boolean; awake: boolean; mood: Mood; ms: Record<string, number> }
interface Job { ask: Ask; movie?: Movie; frame?: Frame; sources: [string, Blob][]; from: number; sent: number; ms: Record<string, number>; resolve: (result: RunResult) => void }

const gigabytes = (globalThis.navigator as Navigator & { deviceMemory?: number } | undefined)?.deviceMemory ?? 4
const ROOM = (gigabytes >= 8 ? 1024 : 256) * 1024 * 1024
const same = (a: Mood, b: Mood) => a.draft === b.draft && a.detail === b.detail && a.off === b.off
const legal = (name: string) => name !== '' && !/^\/|\\|[\0-\x1f]/.test(name) && name.split('/').every((p) => p !== '' && p !== '.' && p !== '..')

class Runtime implements ForgeRuntime {
  readonly ready: Promise<{ version: string }>
  private readonly base: string
  private readonly locale: string
  private readonly voice = new Voice()
  private readonly logs = new Set<(log: ForgeLog) => void>()
  private readonly states = new Set<(status: ForgeStatus) => void>()
  private engine: { threads: number; module: WebAssembly.Module; kit: string } | null = null
  private status: ForgeStatus = { stage: 'download', progress: 0 }
  private sources = new Sources()
  private frames = new Map<string, Frame>()
  private cache?: Cache
  private slots: Slot[] = []
  private mood: Mood = { draft: false, detail: null, off: null }
  private waiting: Job | null = null
  private current: Job | null = null
  private encoding: Job | null = null
  private busy = false
  private count = 0
  private broken: string | null = null
  private closed = false
  private up: (value: { version: string }) => void = () => undefined
  private down: (error: Error) => void = () => undefined

  constructor(base: string, locale: string) {
    this.base = base.endsWith('/') ? base : `${base}/`
    this.locale = locale
    this.ready = new Promise((up, down) => {
      this.up = up
      this.down = down
    })
    this.ready.catch(() => undefined)
    void this.load()
  }

  private say(key: Key, vars?: Record<string, string>): string {
    return this.voice.say(key, vars)
  }

  private set(status: ForgeStatus): void {
    this.status = status
    for (const listener of this.states) listener(status)
  }

  private async load(parallel = true): Promise<void> {
    try {
      const words = this.voice.use(this.locale)
      this.set({ stage: 'download', progress: 0 })
      const got = await download(this.base, (progress) => this.set({ stage: 'download', progress }), parallel)
      await words
      if (this.closed) return
      this.engine = got
      this.set({ stage: 'boot' })
      this.prepare()
    } catch (error) {
      this.fail(error instanceof DownloadError ? this.say('downloadFailed', { file: error.file, why: error.message }) : this.say('bootFailed', { text: error instanceof Error ? error.message : String(error) }))
    }
  }

  private fail(message: string): void {
    this.broken = message
    this.set({ stage: 'failed', message })
    this.down(new Error(message))
    for (const job of [this.current, this.waiting]) if (job) this.finish(job, { ok: false, error: { message } })
    this.current = this.waiting = null
  }

  private prepare(): void {
    if (this.closed || this.broken || !this.engine) return
    while (this.slots.length < 2) {
      const worker = new Worker(new URL('./worker.ts', import.meta.url), { type: 'module' })
      const slot: Slot = { worker, opened: false, woken: false, awake: false, mood: this.mood, ms: {} }
      worker.addEventListener('message', ({ data }: MessageEvent<FromWorker>) => this.hear(slot, data))
      worker.addEventListener('error', (event) => {
        event.preventDefault()
        this.hear(slot, { type: 'broken', text: event.message || 'worker' })
      })
      this.slots.push(slot)
      this.send(slot, { type: 'open', module: this.engine.module, kit: this.engine.kit })
    }
    this.wake()
  }

  private send(slot: Slot, message: ToWorker, move: Transferable[] = []): void {
    slot.worker.postMessage(message, move)
  }

  private wake(): void {
    const slot = this.slots[0]
    if (!slot?.opened || slot.woken) return
    slot.woken = true
    const { draft, detail, off } = this.waiting?.ask ?? this.mood
    slot.mood = { draft, detail, off }
    const { module, threads } = this.engine!
    const cache = this.store()
    try {
      const shared = threads > 1 ? sharedMemory() : undefined
      if (shared) {
        slot.pool = new Pool(module, shared, cache, threads)
        slot.pool.failed = (why) => this.fallback(slot, why)
      }
      this.send(slot, { type: 'wake', mood: slot.mood, threads, shared, cache })
    } catch (error) {
      this.hear(slot, { type: 'broken', text: String(error) })
    }
  }

  private store() {
    try {
      this.cache = this.cache?.turn() ?? Cache.of(ROOM)
    } catch {
      this.cache = undefined
    }
    return this.cache?.buffer
  }

  private close(slot: Slot) {
    slot.worker.terminate()
    slot.pool?.close()
  }

  private retire(slot: Slot): void {
    this.close(slot)
    this.slots = this.slots.filter((s) => s !== slot)
    this.busy = false
    this.prepare()
  }

  private hear(slot: Slot, message: FromWorker): void {
    if (!this.slots.includes(slot)) return
    switch (message.type) {
      case 'frame':
        if (this.current?.movie) {
          this.current.movie.add(message.data)
          this.set({ stage: 'export', frames: (this.status.frames ?? 0) + message.data.count })
        }
        return
      case 'spawn':
        try {
          slot.pool?.run(message)
        } catch (error) {
          this.fallback(slot, String(error))
        }
        return
      case 'opened':
        slot.opened = true
        return this.wake()
      case 'awake':
        slot.awake = true
        slot.ms = message.ms
        if (this.status.stage === 'boot') this.set({ stage: 'idle' })
        this.up({ version: message.version })
        return this.next()
      case 'stage':
        if (this.current) this.set({ stage: message.stage })
        return
      case 'log':
        if (this.current?.ask.id === message.log.run) for (const listener of this.logs) listener(message.log)
        return
      case 'done': {
        const job = this.current
        if (!job || job.ask.id !== message.outcome.id) return
        this.current = null
        if (job.movie) this.encoding = job
        if (message.cache) this.cache = new Cache(message.cache)
        this.retire(slot)
        if (!job.movie) this.set({ stage: 'idle' })
        void this.answer(job, message.outcome).catch(e => this.finish(job, { error: { message: e instanceof Error ? e.message : String(e) } }))
        return
      }
      case 'broken': {
        const text = this.say('bootFailed', { text: message.text })
        if (this.slots[0] !== slot) {
          slot.worker.terminate()
          this.slots = this.slots.filter(s => s !== slot)
          return
        }
        const job = this.current
        this.current = null
        if (!slot.awake && !job) {
          if (this.engine && this.engine.threads > 1) return this.fallback(slot, message.text)
          return this.fail(text)
        }
        if (job) this.finish(job, { ok: false, error: { message: text } })
        this.set({ stage: 'idle' })
        return this.retire(slot)
      }
    }
  }

  private fallback(slot: Slot, reason: string) {
    if (slot !== this.slots[0]) return
    if (this.engine?.threads === 1) return this.hear(slot, { type: 'broken', text: reason })
    console.warn('Forge thread stopped', reason)
    for (const s of this.slots) this.close(s)
    this.slots = []
    this.engine = null
    this.busy = false
    if (this.current) {
      const job = this.current
      this.current = null
      job.movie?.close()
      job.movie = undefined
      this.waiting = job
    }
    void this.load(false)
  }

  private next(): void {
    const slot = this.slots[0]
    if (!this.waiting || !slot || this.busy) return
    if (!slot.awake) return this.wake()
    if (!same(slot.mood, this.waiting.ask)) return this.retire(slot)
    const job = this.waiting
    this.waiting = null
    this.current = job
    this.busy = true
    job.sent = performance.now()
    job.ms = { ...job.ms, ...slot.ms, threads: this.engine!.threads }
    this.mood = { draft: job.ask.draft, detail: job.ask.detail, off: job.ask.off }
    const { files: _, ...ask } = job.ask
    try {
      if (ask.render === 'video') job.movie = new Movie(error => {
        if (this.current !== job || slot !== this.slots[0]) return
        this.current = null
        this.finish(job, { error: { message: error.message } })
        this.set({ stage: 'idle' })
        this.retire(slot)
      })
      this.send(slot, { type: 'run', ask: { ...ask, sources: job.sources, reuse: job.frame?.keys() ?? [] } })
    } catch (e) {
      this.hear(slot, { type: 'broken', text: String(e) })
    }
  }

  private finish(job: Job, part: Partial<RunResult>): void {
    if (this.encoding === job) {
      this.encoding = null
      this.set({ stage: 'idle' })
    }
    job.movie?.close()
    job.resolve({ id: job.ask.id, ok: false, cancelled: false, glb: null, report: null, error: null, ...part, ms: { script: 0, ...job.ms, ...part.ms, wait: job.sent - job.from, total: performance.now() - job.from } })
  }

  private async answer(job: Job, outcome: (FromWorker & { type: 'done' })['outcome']): Promise<void> {
    const files = Object.keys(job.ask.files)
    const error = outcome.failure ? await explain(outcome.failure, job.ask, this.voice) : null
    if (!error && job.movie) outcome.media = [await job.movie.finish()]
    if (job.ask.id !== this.count) return this.finish(job, { cancelled: true })
    if (!error && outcome.scans) this.sources.remember(outcome.scans)
    const glb = !error && job.frame ? job.frame.accept(outcome) : outcome.glb
    this.finish(job, { ok: !error, glb, media: outcome.media, report: reported(outcome, files, this.voice.translate), error, ms: { ...outcome.ms, script: outcome.ms.script ?? 0, total: 0 } })
  }

  async run(request: RunRequest): Promise<RunResult> {
    this.stop()
    const { entry, vars = {}, sketch = false, check = false, detail = null } = request
    const draft = request.draft ?? sketch
    const id = ++this.count
    const early = (message: string, file: string) => Promise.resolve<RunResult>({ id, ok: false, cancelled: false, glb: null, report: null, error: { message, file }, ms: { total: 0, script: 0 } })
    if (this.closed || this.broken) return early(this.broken || 'Runtime disposed', entry)
    const odd = Object.keys(request.files).find((name) => !legal(name))
    if (odd !== undefined) return early(this.say('badPath', { file: odd }), odd)
    if (!Object.hasOwn(request.files, entry)) return early(this.say('noEntry', { file: entry }), entry)
    if (!(request.files[entry] as string).trim()) return early(this.say('emptyEntry', { file: entry }), entry)
    const from = performance.now()
    const values = { ...vars }
    const { isolate, render, bare } = request
    const preview = !render && !!request.preview
    if (render === 'video' && typeof VideoEncoder === 'undefined') return early('Video export requires WebCodecs in a secure browser context.', entry)
    const got = await this.sources.update({ ...request.files }, () => this.count === id)
    if (!got || this.count !== id) return { ...(await early('', entry)), cancelled: true, error: null }
    if (this.broken) return early(this.broken, entry)
    const { files, invalid, sources, changed, scans } = got
    const off = values.off === undefined ? null : String(values.off)
    const key = [sketch, draft].join('/')
    if (preview && !this.frames.has(key)) this.frames.set(key, new Frame())
    return new Promise((resolve) => {
      const ask = { id, render, files, scans, invalid, entry, vars: values, draft, sketch, bare, check, detail, off, preview, isolate: preview ? isolate : undefined }
      this.waiting = { ask, frame: preview ? this.frames.get(key) : undefined, sources, from, sent: from, ms: { changed }, resolve }
      this.next()
    })
  }

  stop(): void {
    this.count++
    if (this.encoding) this.finish(this.encoding, { cancelled: true })
    const { waiting, current } = this
    this.waiting = this.current = null
    if (waiting) this.finish(waiting, { cancelled: true })
    if (!current) return
    this.finish(current, { cancelled: true })
    this.set({ stage: 'idle' })
    this.retire(this.slots[0] as Slot)
  }

  reset(): void {
    this.stop()
    this.sources = new Sources()
    this.frames.clear()
    this.cache = undefined
    this.mood = { draft: false, detail: null, off: null }
    if (this.slots[0]?.woken) this.retire(this.slots[0])
  }

  types(): Promise<{ path: string; text: string }[]> {
    return declarations(this.base, this.locale)
  }

  onLog(listener: (log: ForgeLog) => void): () => void {
    this.logs.add(listener)
    return () => void this.logs.delete(listener)
  }

  onStatus(listener: (status: ForgeStatus) => void): () => void {
    this.states.add(listener)
    listener(this.status)
    return () => void this.states.delete(listener)
  }

  dispose(): void {
    this.closed = true
    this.stop()
    for (const slot of this.slots) this.close(slot)
    this.slots = []
    this.frames.clear()
    this.cache = undefined
    this.sources = new Sources()
    this.states.clear()
    this.logs.clear()
  }
}

export const createForge: CreateForge = (options = {}) => new Runtime(options.base ?? '/forge/', options.locale ?? 'en')
export type * from './types'
