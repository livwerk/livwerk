import { MeshoptSimplifier } from 'three/examples/jsm/libs/meshopt_simplifier.module.js'

export interface Range { start: number; count: number; error: number }
export interface Shape {
  index: Uint32Array
  position: Float32Array
  normal?: Float32Array
}
export interface Coarse {
  index: Uint32Array
  ranges: Range[]
  copies?: Uint32Array
  position?: Float32Array
}

function islands(index: Uint32Array, vertices: number) {
  const up = new Uint32Array(vertices).map((_, i) => i)
  const root = (i: number) => {
    while (up[i] !== i) i = up[i] = up[up[i]!]!
    return i
  }
  for (let i = 0; i < index.length; i += 3) {
    const a = root(index[i]!)
    up[root(index[i + 1]!)] = a
    up[root(index[i + 2]!)] = a
  }
  const groups = new Map<number, number[]>()
  for (let i = 0; i < index.length; i += 3) {
    const r = root(index[i]!), g = groups.get(r)
    if (g) g.push(i)
    else groups.set(r, [i])
  }
  return [...groups.values()]
}

const noise = (i: number) => {
  let h = Math.imul(i + 1, 0x8da6b343)
  h = Math.imul(h ^ h >>> 15, 0x2c1b3c6d)
  return ((h ^ h >>> 12) >>> 0) / 2 ** 32
}

function scatter(shape: Shape, parts: number[][]): Coarse {
  const { index, position } = shape, order = parts.map((p, i) => ({ p, k: noise(i) })).sort((a, b) => a.k - b.k)
  const out: number[] = [...index], copies: number[] = [], moved: number[] = [], ranges: Range[] = [{ start: 0, count: index.length, error: 0 }]
  const base = position.length / 3
  for (const keep of [0.45, 0.18, 0.07]) {
    const start = out.length, grow = Math.min(2.4, Math.sqrt(1 / keep)), many = Math.ceil(order.length * keep)
    let size = 0
    for (const { p } of order.slice(0, many)) {
      const seen = new Map<number, number>(), mid = [0, 0, 0]
      for (const t of p) for (let k = 0; k < 3; k++) seen.set(index[t + k]!, -1)
      for (const v of seen.keys()) for (let k = 0; k < 3; k++) mid[k]! += position[v * 3 + k]! / seen.size
      let far = 0
      for (const v of seen.keys()) {
        seen.set(v, base + copies.length)
        copies.push(v)
        for (let k = 0; k < 3; k++) {
          const d = position[v * 3 + k]! - mid[k]!
          far = Math.max(far, Math.abs(d))
          moved.push(mid[k]! + d * grow)
        }
      }
      size += far
      for (const t of p) for (let k = 0; k < 3; k++) out.push(seen.get(index[t + k]!)!)
    }
    ranges.push({ start, count: out.length - start, error: size / many * 0.22 * grow })
  }
  return { index: new Uint32Array(out), ranges, copies: new Uint32Array(copies), position: new Float32Array(moved) }
}

export async function coarsen(shape: Shape): Promise<Coarse> {
  await MeshoptSimplifier.ready
  const { index, position, normal } = shape, parts = islands(index, position.length / 3)
  if (parts.length > 60 && index.length / 3 / parts.length < 40) return scatter(shape, parts)
  const scale = MeshoptSimplifier.getScale(position, 3), ranges: Range[] = [{ start: 0, count: index.length, error: 0 }]
  const pieces = [index]
  let total = index.length
  for (const [ratio, limit] of [[0.34, 0.01], [0.11, 0.03], [0.035, 0.09]] as const) {
    const [next, error] = MeshoptSimplifier.simplifyWithAttributes(index, position, 3, normal ?? new Float32Array(position.length), 3, normal ? [0.3, 0.3, 0.3] : [0, 0, 0], null, Math.max(36, Math.floor(index.length * ratio / 3) * 3), limit, ['Prune'])
    const last = ranges.at(-1)!
    if (next.length < 3 || next.length > last.count * 0.75) continue
    ranges.push({ start: total, count: next.length, error: Math.max(error * scale, last.error * 1.01) })
    pieces.push(next)
    total += next.length
  }
  const all = new Uint32Array(total)
  let at = 0
  for (const p of pieces) { all.set(p, at); at += p.length }
  return { index: all, ranges }
}
