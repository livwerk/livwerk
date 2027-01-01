import { explain } from './explain'
import { DownloadError, declarations, download } from './fetch'
import type { Ask, FromWorker, Mood, ToWorker } from './protocol'
import { reported } from './report'
import { type Key, Voice } from './say'
import { Sources } from './sources'
import { Frame } from './transfer'
import type { CreateForge, ForgeLog, ForgeRuntime, ForgeStatus, RunRequest, RunResult } from './types'

interface Slot { worker: Worker; timeout?: ReturnType<typeof setTimeout>; lane?: Lane; warm?: boolean; opened: boolean; woken: boolean; awake: boolean; mood: Mood; ms: Record<string, number> }
interface Lane { memory: ArrayBuffer | null; frame: Frame }
interface Job { ask: Ask; lane?: Lane; sources: [string, Blob][]; from: number; sent: number; ms: Record<string, number>; resolve: (result: RunResult) => void }

const same = (a: Mood, b: Mood) => a.draft === b.draft && a.detail === b.detail && a.off === b.off
const legal = (name: string) => name !== '' && !/^\/|\\|[\0-\x1f]/.test(name) && name.split('/').every((p) => p !== '' && p !== '.' && p !== '..')

class Runtime implements ForgeRuntime {
  readonly ready: Promise<{ version: string }>
  private readonly base: string
  private readonly locale: string
  private readonly voice = new Voice()
  private readonly logs = new Set<(log: ForgeLog) => void>()
  private readonly states = new Set<(status: ForgeStatus) => void>()
  private engine: { module: WebAssembly.Module; kit: string } | null = null
  private status: ForgeStatus = { stage: 'download', progress: 0 }
  private sources = new Sources()
  private lanes = new Map<string, Lane>()
  private slots: Slot[] = []
  private mood: Mood = { draft: false, detail: null, off: null }
  private waiting: Job | null = null
  private current: Job | null = null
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

  private async load(): Promise<void> {
    try {
      const words = this.voice.use(this.locale)
      this.set({ stage: 'download', progress: 0 })
      const got = await download(this.base, (progress) => this.set({ stage: 'download', progress }))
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
    if (!slot?.opened || slot.woken || (!this.waiting && this.status.stage !== 'boot')) return
    slot.woken = true
    const { draft, detail, off } = this.waiting?.ask ?? this.mood
    slot.mood = { draft, detail, off }
    slot.lane = this.waiting?.lane
    const memory = slot.lane?.memory ?? null
    if (slot.lane) slot.lane.memory = null
    slot.warm = !!memory
    this.send(slot, { type: 'wake', memory, mood: slot.mood }, memory ? [memory] : [])
  }

  private retire(slot: Slot): void {
    clearTimeout(slot.timeout)
    slot.worker.terminate()
    this.slots = this.slots.filter((s) => s !== slot)
    this.busy = false
    this.prepare()
  }

  private hear(slot: Slot, message: FromWorker): void {
    if (!this.slots.includes(slot)) return
    switch (message.type) {
      case 'opened':
        slot.opened = true
        return this.wake()
      case 'back':
        if (slot.lane) slot.lane.memory = message.memory
        return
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
        slot.timeout = setTimeout(() => { if (this.slots[0] === slot) this.retire(slot) }, 900)
        this.set({ stage: 'idle' })
        void this.answer(job, message.outcome).catch(e => this.finish(job, { error: { message: String(e) } }))
        return
      }
      case 'kept':
        if (slot.lane && message.memory) {
          slot.lane.memory = message.memory
          let used = message.memory.byteLength
          for (const lane of this.lanes.values()) {
            if (lane === slot.lane || !lane.memory) continue
            if (lane.memory.byteLength + used > 512 * 1024 * 1024) lane.memory = null
            else used += lane.memory.byteLength
          }
        }
        return this.retire(slot)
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
          if (slot.warm && slot.lane) {
            slot.lane.memory = null
            return this.retire(slot)
          }
          return this.fail(text)
        }
        if (job) this.finish(job, { ok: false, error: { message: text } })
        this.set({ stage: 'idle' })
        return this.retire(slot)
      }
    }
  }

  private next(): void {
    const slot = this.slots[0]
    if (!this.waiting || !slot || this.busy) return
    if (!slot.awake) return this.wake()
    if (!same(slot.mood, this.waiting.ask) || (slot.warm && this.waiting.lane !== slot.lane)) return this.retire(slot)
    const job = this.waiting
    this.waiting = null
    this.current = job
    this.busy = true
    job.sent = performance.now()
    slot.lane = job.lane
    job.ms = { ...job.ms, ...slot.ms, warm: Number(slot.warm) }
    this.mood = { draft: job.ask.draft, detail: job.ask.detail, off: job.ask.off }
    const { files: _, ...ask } = job.ask
    try {
      this.send(slot, { type: 'run', ask: { ...ask, sources: job.sources, reuse: job.lane?.frame.keys() ?? [] } })
    } catch (e) {
      this.hear(slot, { type: 'broken', text: String(e) })
    }
  }

  private finish(job: Job, part: Partial<RunResult>): void {
    job.resolve({ id: job.ask.id, ok: false, cancelled: false, glb: null, report: null, error: null, ...part, ms: { script: 0, ...job.ms, ...part.ms, wait: job.sent - job.from, total: performance.now() - job.from } })
  }

  private async answer(job: Job, outcome: (FromWorker & { type: 'done' })['outcome']): Promise<void> {
    const files = Object.keys(job.ask.files)
    const error = outcome.failure ? await explain(outcome.failure, job.ask, this.voice) : null
    if (job.ask.id !== this.count) return this.finish(job, { cancelled: true })
    const glb = !error && job.ask.preview && job.lane ? job.lane.frame.accept(outcome) : outcome.glb
    this.finish(job, { ok: !error, glb, report: reported(outcome, files, this.voice.translate), error, ms: { ...outcome.ms, script: outcome.ms.script ?? 0, total: 0 } })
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
    const { preview = false, isolate, cold = false } = request
    const got = await this.sources.update({ ...request.files }, () => this.count === id)
    if (!got || this.count !== id) return { ...(await early('', entry)), cancelled: true, error: null }
    if (this.broken) return early(this.broken, entry)
    const { files, invalid, sources, changed } = got
    const off = values.off === undefined ? null : String(values.off)
    const key = [preview, sketch, draft].join('/')
    const lane = (cold ? undefined : this.lanes.get(key)) ?? { memory: null, frame: new Frame() }
    if (!cold) this.lanes.set(key, lane)
    return new Promise((resolve) => {
      const ask = { id, files, invalid, entry, vars: values, draft, sketch, check, detail, off, preview, cold, isolate: preview ? isolate : undefined }
      this.waiting = { ask, lane, sources, from, sent: from, ms: { changed }, resolve }
      this.next()
    })
  }

  stop(): void {
    this.count++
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
    this.lanes.clear()
    this.mood = { draft: false, detail: null, off: null }
    const slot = this.slots[0]
    if (slot?.lane) this.retire(slot)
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
    for (const slot of this.slots) {
      clearTimeout(slot.timeout)
      slot.worker.terminate()
    }
    this.slots = []
    this.lanes.clear()
    this.sources = new Sources()
    this.states.clear()
    this.logs.clear()
  }
}

export const createForge: CreateForge = (options = {}) => new Runtime(options.base ?? '/forge/', options.locale ?? 'en')
export type * from './types'
