import * as T from 'three/webgpu'
import type { Coarse } from './lods'

const known = new WeakMap<T.BufferGeometry, Promise<Made | null>>()

export interface Made {
  geometry: T.BufferGeometry
  ranges: Coarse['ranges']
}

const waiting = new Map<number, (made: Coarse | null) => void>()
let crew: Worker[] = []
let count = 0
let rest: ReturnType<typeof setTimeout> | undefined

function hire() {
  if (crew.length) return
  crew = Array.from({ length: Math.min(4, Math.max(1, (navigator.hardwareConcurrency ?? 4) - 2)) }, () => {
    const w = new Worker(new URL('./lods.worker.ts', import.meta.url), { type: 'module' })
    w.onmessage = (e: MessageEvent<{ id: number; made: Coarse | null }>) => {
      waiting.get(e.data.id)?.(e.data.made)
      waiting.delete(e.data.id)
      if (!waiting.size) rest = setTimeout(() => { for (const c of crew.splice(0)) c.terminate() }, 4000)
    }
    return w
  })
}

function floats(a: T.BufferAttribute | T.InterleavedBufferAttribute | undefined) {
  if (!a) return undefined
  const out = new Float32Array(a.count * 3)
  for (let i = 0; i < a.count; i++) out.set([a.getX(i), a.getY(i), a.getZ(i)], i * 3)
  return out
}

async function make(g: T.BufferGeometry): Promise<Made | null> {
  const { position, normal } = g.attributes
  if (!position) return null
  const index = g.index ? Uint32Array.from(g.index.array) : new Uint32Array(position.count).map((_, i) => i)
  const id = ++count
  clearTimeout(rest)
  hire()
  const made = await new Promise<Coarse | null>(done => {
    waiting.set(id, done)
    crew[id % crew.length]!.postMessage({ id, shape: { index, position: floats(position), normal: floats(normal) } })
  })
  if (!made || made.ranges.length < 2) return null
  const out = new T.BufferGeometry()
  const extra = made.copies
  for (const [name, a] of Object.entries(g.attributes)) {
    if (!extra) { out.setAttribute(name, a); continue }
    const type = a.array.constructor as new (n: number) => T.TypedArray, n = a.itemSize, data = new type((a.count + extra.length) * n)
    const copy = new T.BufferAttribute(data, n, a.normalized)
    for (let i = 0; i < a.count; i++) for (let k = 0; k < n; k++) data[i * n + k] = a.array[('data' in a ? i * a.data.stride + a.offset : i * n) + k]!
    const fit = a.normalized ? (v: number) => Math.min(1, Math.max(data instanceof Uint16Array || data instanceof Uint8Array ? 0 : -1, v)) : (v: number) => v
    extra.forEach((from, i) => {
      if (name === 'position') copy.setXYZ(a.count + i, ...([0, 1, 2].map(k => fit(made.position![i * 3 + k]!)) as [number, number, number]))
      else for (let k = 0; k < n; k++) data[(a.count + i) * n + k] = data[from * n + k]!
    })
    out.setAttribute(name, copy)
  }
  out.setIndex(new T.BufferAttribute(made.index, 1))
  return { geometry: out, ranges: made.ranges }
}

export function coarse(g: T.BufferGeometry) {
  let job = known.get(g)
  if (!job) known.set(g, job = make(g).catch(() => null))
  return job
}
