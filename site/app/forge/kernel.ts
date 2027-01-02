import type { VideoFrameData } from './protocol'
import { Disk } from './disk'
import { Exit, wasi } from './wasi'

export type Scripts = (() => unknown)[]

export interface KernelHost {
  spawn?: (arg: number) => number
  frame?: (data: VideoFrameData) => boolean
  scripts: (code: string) => unknown
  fault: (error: unknown) => string
  print: (fd: 1 | 2, text: string) => void
}

interface Exports {
  memory: WebAssembly.Memory
  _initialize?: () => void
  __tls_base?: WebAssembly.Global
  wasi_thread_start: (id: number, arg: number) => void
  forge_room: (len: number) => number
  forge_out: () => number
  forge_boot: (ptr: number, len: number) => number
  forge_start: (ptr: number, len: number) => number
  forge_link: (ptr: number, len: number) => number
  forge_linked: () => number
  forge_call: (name: number, nameLen: number, args: number, argsLen: number) => number
  forge_finish: (ptr: number, len: number) => number
  forge_world: (ptr: number, len: number) => number
  forge_hunt: (ptr: number, len: number) => number
  forge_types: () => number
}

export type Answer<T> = { ok: T; err?: undefined } | { ok?: undefined; err: string }

export class Dead extends Error {
  override readonly cause: unknown
  constructor(cause: unknown) {
    super(cause instanceof Error ? cause.message : String(cause))
    this.cause = cause
  }
}

const PAGE = 65536

export class Kernel {
  readonly disk: Disk
  dead: Dead | null = null
  panic = ''
  private readonly wasm: Exports
  private readonly encoder = new TextEncoder()
  private readonly decoder = new TextDecoder()

  constructor(module: WebAssembly.Module, host: KernelHost, memory: ArrayBuffer | null, private readonly shared?: WebAssembly.Memory, initialized = false) {
    const wall = Date.now
    const tick = performance.now.bind(performance)
    const origin = BigInt(Math.round(performance.timeOrigin * 1e6))
    const real = () => BigInt(wall()) * 1000000n
    this.disk = new Disk(real)
    let pending = new Uint8Array(0)
    const instance = new WebAssembly.Instance(module, {
      env: shared ? { memory: shared } : {},
      wasi: { 'thread-spawn': (arg: number) => host.spawn?.(arg) ?? -1 },
      wasi_snapshot_preview1: wasi({
        memory: () => this.wasm.memory.buffer as ArrayBuffer,
        disk: this.disk,
        real,
        mono: () => origin + BigInt(Math.round(tick() * 1e6)),
        random: crypto.getRandomValues.bind(crypto),
        print: (fd, text) => {
          if (fd === 2 && /panicked at|stack overflow|memory allocation/.test(this.panic + text)) this.panic += `${text}\n`
          host.print(fd, text)
        },
      }) as WebAssembly.ModuleImports,
      forge_host: {
        send_frame: (ptr: number, width: number, height: number, fps: number, count: number) => {
          if (!host.frame) return 0
          const rgb = new Uint8Array(this.wasm.memory.buffer, ptr >>> 0, width * height * 3).slice().buffer
          return Number(host.frame({ rgb, width, height, fps, count }))
        },
        run_script: (ptr: number, len: number, failed: number) => {
          let bad = 0
          let text: string
          try {
            text = String(host.scripts(this.read(ptr, len)) ?? '')
          } catch (error) {
            if (error instanceof Dead) throw error
            bad = 1
            text = host.fault(error)
          }
          pending = this.encoder.encode(text)
          new DataView(this.wasm.memory.buffer).setUint32(failed >>> 0, bad, true)
          return pending.length
        },
        take_text: (to: number) => new Uint8Array(this.wasm.memory.buffer, to >>> 0, pending.length).set(pending),
      },
    })
    this.wasm = instance.exports as unknown as Exports
    if (shared && !(this.wasm._initialize && this.wasm.__tls_base)) throw new Error('Shared WASM requires WASI reactor initialization')
    if (initialized) return
    if (memory) {
      const missing = memory.byteLength - this.wasm.memory.buffer.byteLength
      if (missing > 0) this.wasm.memory.grow(missing / PAGE)
      new Uint8Array(this.wasm.memory.buffer).set(new Uint8Array(memory))
    } else this.wasm._initialize?.()
  }

  thread(id: number, arg: number) {
    this.wasm.wasi_thread_start(id, arg)
  }

  get tls(): number {
    return this.wasm.__tls_base?.value ?? 0
  }

  set tls(base: number) {
    this.wasm.__tls_base!.value = base
  }

  get bytes(): number {
    return this.wasm.memory.buffer.byteLength
  }

  fork(): ArrayBuffer {
    return new Uint8Array(this.wasm.memory.buffer).slice().buffer
  }

  private read(ptr: number, len: number): string {
    const bytes = new Uint8Array(this.wasm.memory.buffer, ptr >>> 0, len >>> 0)
    return this.decoder.decode(this.shared ? bytes.slice() : bytes)
  }

  private give(text: string): [number, number] {
    const bytes = this.encoder.encode(text)
    const ptr = this.wasm.forge_room(bytes.length) >>> 0
    new Uint8Array(this.wasm.memory.buffer).set(bytes, ptr)
    return [ptr, bytes.length]
  }

  private into<T>(work: () => T): T {
    if (this.dead) throw this.dead
    try {
      return work()
    } catch (error) {
      this.dead = error instanceof Dead ? error : new Dead(error instanceof Exit ? new Error(this.panic || error.message) : error)
      throw this.dead
    }
  }

  private ask<T>(name: 'forge_boot' | 'forge_start' | 'forge_link' | 'forge_world' | 'forge_hunt', ask: unknown): Answer<T> {
    return this.into(() => {
      const len = this.wasm[name](...this.give(JSON.stringify(ask)))
      return JSON.parse(this.read(this.wasm.forge_out(), len)) as Answer<T>
    })
  }

  boot(ask: unknown): Answer<{ version: string }> {
    return this.ask('forge_boot', ask)
  }

  start(ask: unknown): Answer<{ key: string; text: string }> {
    return this.ask('forge_start', ask)
  }

  link(spec: string, from: string): Answer<{ key: string; text: string }> {
    return this.ask('forge_link', { spec, from })
  }

  world(ask: unknown): Answer<unknown> {
    return this.ask('forge_world', ask)
  }

  hunt(ask: unknown): { ask?: unknown; told?: string } | null {
    return this.ask<{ ask?: unknown; told?: string } | null>('forge_hunt', ask).ok ?? null
  }

  linked(): Answer<null> {
    return this.into(() => {
      const len = this.wasm.forge_linked()
      return JSON.parse(this.read(this.wasm.forge_out(), len)) as Answer<null>
    })
  }

  call(name: string, args: string): string {
    return this.into(() => {
      const [a, an] = this.give(name)
      const [b, bn] = this.give(args)
      const len = this.wasm.forge_call(a, an, b, bn)
      return this.read(this.wasm.forge_out(), len)
    })
  }

  finish(error: string | null): number {
    return this.into(() => this.wasm.forge_finish(...this.give(JSON.stringify({ error }))))
  }

  types(): string {
    return this.into(() => {
      const len = this.wasm.forge_types()
      return this.read(this.wasm.forge_out(), len)
    })
  }
}
