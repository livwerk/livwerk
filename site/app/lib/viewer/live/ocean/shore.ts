import * as T from 'three/webgpu'
import { uniform } from 'three/tsl'
import type { Patch } from '../grass'

const SIDE = 384, FAR = 1e4

export interface Coast {
  fill(at: Patch, out: { height: Float32Array }): void
  reach?: number
}

export interface Crag { x: number; y: number; z: number; outX: number; outZ: number; steep: number; far: number }

export class Shore {
  readonly map: T.DataTexture
  readonly area = uniform(new T.Vector4(0, 0, 1, 0))
  crags: Crag[] = []
  private height = new Float32Array(SIDE * SIDE)
  private data = new Float32Array(SIDE * SIDE * 4)
  private near = new Int32Array(SIDE * SIDE)
  private middle = new T.Vector2(Infinity, 0)
  readonly reach: number

  constructor(private coast: Coast, private level: number) {
    this.reach = coast.reach ?? 220
    this.map = new T.DataTexture(this.data, SIDE, SIDE, T.RGBAFormat, T.FloatType)
    this.map.minFilter = this.map.magFilter = T.LinearFilter
  }

  renew() {
    this.middle.x = Infinity
  }

  move(x: number, z: number) {
    if (Math.max(Math.abs(x - this.middle.x), Math.abs(z - this.middle.y)) < this.reach * 0.25) return false
    this.middle.set(x, z)
    const step = this.reach * 2 / SIDE, x0 = Math.round(x / step) * step - this.reach, z0 = Math.round(z / step) * step - this.reach
    this.coast.fill({ x: x0, z: z0, step, n: SIDE }, { height: this.height })
    this.spread(step)
    this.find(x0, z0, step)
    this.map.needsUpdate = true
    this.area.value.set(x0, z0, step, 1)
    return true
  }

  private spread(step: number) {
    const { height, near, data, level } = this, land = (i: number) => height[i]! > level
    near.fill(-1)
    const line: number[] = []
    for (let z = 1; z < SIDE - 1; z++) for (let x = 1; x < SIDE - 1; x++) {
      const i = z * SIDE + x
      if (land(i) !== land(i + 1) || land(i) !== land(i - 1) || land(i) !== land(i + SIDE) || land(i) !== land(i - SIDE)) { near[i] = i; line.push(i) }
    }
    const far = (i: number, j: number) => ((i % SIDE) - (j % SIDE)) ** 2 + ((i / SIDE | 0) - (j / SIDE | 0)) ** 2
    if (line.length) for (let jump = SIDE / 2 | 0; jump >= 1; jump >>= 1) {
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
      data[i * 4] = height[i]!
      data[i * 4 + 1] = land(i) ? -d : d
      const dx = seed < 0 ? 0 : (seed % SIDE) - (i % SIDE), dz = seed < 0 ? 0 : (seed / SIDE | 0) - (i / SIDE | 0), long = Math.hypot(dx, dz) || 1, side = land(i) ? -1 : 1
      data[i * 4 + 2] = dx / long * side
      data[i * 4 + 3] = dz / long * side
    }
  }

  private find(x0: number, z0: number, step: number) {
    const { height, near, level } = this, all: Crag[] = [], reach = Math.max(2, Math.round(3 / step))
    for (let z = reach; z < SIDE - reach; z += 2) for (let x = reach; x < SIDE - reach; x += 2) {
      const i = z * SIDE + x
      if (near[i] !== i) continue
      const gx = (height[i + reach]! - height[i - reach]!) / (2 * reach * step), gz = (height[i + reach * SIDE]! - height[i - reach * SIDE]!) / (2 * reach * step), steep = Math.hypot(gx, gz)
      if (steep < 0.7) continue
      const at = { x: x0 + x * step, z: z0 + z * step }
      all.push({ ...at, y: level, outX: -gx / steep, outZ: -gz / steep, steep, far: Math.hypot(at.x - this.middle.x, at.z - this.middle.y) })
    }
    const keep = Math.max(1, Math.ceil(all.length / 360))
    this.crags = all.filter((_, i) => i % keep === 0)
  }

  dispose() {
    this.map.dispose()
  }
}
