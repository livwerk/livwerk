import type { Crag } from './shore'

const SIDE = 384, FAR = 1e4

export interface Ask { height: Float32Array; level: number; x0: number; z0: number; step: number; x: number; z: number }

function spread({ height, level, step }: Ask, near: Int32Array) {
  const data = new Float32Array(SIDE * SIDE * 4), land = (i: number) => height[i]! > level
  const far = (i: number, j: number) => ((i % SIDE) - (j % SIDE)) ** 2 + ((i / SIDE | 0) - (j / SIDE | 0)) ** 2
  let any = false
  near.fill(-1)
  for (let z = 1; z < SIDE - 1; z++) for (let x = 1; x < SIDE - 1; x++) {
    const i = z * SIDE + x
    if (land(i) !== land(i + 1) || land(i) !== land(i - 1) || land(i) !== land(i + SIDE) || land(i) !== land(i - SIDE)) { near[i] = i; any = true }
  }
  if (any) for (let jump = SIDE / 2 | 0; jump >= 1; jump >>= 1) {
    for (let z = 0; z < SIDE; z++) for (let x = 0; x < SIDE; x++) {
      const i = z * SIDE + x
      for (let dz = -1; dz <= 1; dz++) for (let dx = -1; dx <= 1; dx++) {
        const X = x + dx * jump, Z = z + dz * jump
        if (X < 0 || Z < 0 || X >= SIDE || Z >= SIDE) continue
        const seed = near[Z * SIDE + X]!
        if (seed >= 0 && (near[i]! < 0 || far(i, seed) < far(i, near[i]!))) near[i] = seed
      }
    }
  }
  for (let i = 0; i < SIDE * SIDE; i++) {
    const seed = near[i]!, d = seed < 0 ? FAR : Math.sqrt(far(i, seed)) * step
    const dx = seed < 0 ? 0 : (seed % SIDE) - (i % SIDE), dz = seed < 0 ? 0 : (seed / SIDE | 0) - (i / SIDE | 0), long = Math.hypot(dx, dz) || 1, side = land(i) ? -1 : 1
    data[i * 4] = height[i]!
    data[i * 4 + 1] = d * side
    data[i * 4 + 2] = dx / long * side
    data[i * 4 + 3] = dz / long * side
  }
  return data
}

function find({ height, level, x0, z0, step, x: mx, z: mz }: Ask, near: Int32Array) {
  const all: Crag[] = [], reach = Math.max(2, Math.round(3 / step))
  for (let z = reach; z < SIDE - reach; z += 2) for (let x = reach; x < SIDE - reach; x += 2) {
    const i = z * SIDE + x
    if (near[i] !== i) continue
    const gx = (height[i + reach]! - height[i - reach]!) / (2 * reach * step), gz = (height[i + reach * SIDE]! - height[i - reach * SIDE]!) / (2 * reach * step), steep = Math.hypot(gx, gz)
    if (steep < 0.7) continue
    const at = { x: x0 + x * step, z: z0 + z * step }
    all.push({ ...at, y: level, outX: -gx / steep, outZ: -gz / steep, steep, far: Math.hypot(at.x - mx, at.z - mz) })
  }
  const keep = Math.max(1, Math.ceil(all.length / 360))
  return all.filter((_, i) => i % keep === 0)
}

self.onmessage = (e: MessageEvent<Ask>) => {
  const near = new Int32Array(SIDE * SIDE), data = spread(e.data, near), { x0, z0, step, height } = e.data
  self.postMessage({ data, crags: find(e.data, near), x0, z0, step, height }, { transfer: [data.buffer, height.buffer] })
}
