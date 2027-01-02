import * as T from 'three/webgpu'
import { uniform } from 'three/tsl'
import type { Patch } from '../grass'

const SIDE = 384

export interface Coast {
  fill(at: Patch, out: { height: Float32Array }): void
  reach?: number
}

export interface Crag { x: number; y: number; z: number; outX: number; outZ: number; steep: number; far: number; drop?: number }

export class Shore {
  readonly map: T.DataTexture
  readonly area = uniform(new T.Vector4(0, 0, 1, 0))
  crags: Crag[] = []
  private height: Float32Array | null = new Float32Array(SIDE * SIDE)
  private done = false
  private worker = new Worker(new URL('./shore.worker.ts', import.meta.url), { type: 'module' })
  private middle = new T.Vector2(Infinity, 0)
  readonly reach: number

  constructor(private coast: Coast, private level: number) {
    this.reach = coast.reach ?? 220
    this.map = new T.DataTexture(new Float32Array(SIDE * SIDE * 4), SIDE, SIDE, T.RGBAFormat, T.FloatType)
    this.map.minFilter = this.map.magFilter = T.LinearFilter
    this.worker.onmessage = (e: MessageEvent<{ data: Float32Array; crags: Crag[]; x0: number; z0: number; step: number; height: Float32Array }>) => {
      const { data, crags, x0, z0, step, height } = e.data
      this.height = height
      this.crags = crags
      this.map.image.data = data
      this.map.needsUpdate = true
      this.area.value.set(x0, z0, step, 1)
      this.done = true
    }
  }

  renew() {
    this.middle.x = Infinity
  }

  move(x: number, z: number) {
    const fresh = this.done
    this.done = false
    if (!this.height || Math.max(Math.abs(x - this.middle.x), Math.abs(z - this.middle.y)) < this.reach * 0.25) return fresh
    this.middle.set(x, z)
    const { height } = this, step = this.reach * 2 / SIDE, x0 = Math.round(x / step) * step - this.reach, z0 = Math.round(z / step) * step - this.reach
    this.coast.fill({ x: x0, z: z0, step, n: SIDE }, { height })
    this.height = null
    this.worker.postMessage({ height, level: this.level, x0, z0, step, x, z }, [height.buffer])
    return fresh
  }

  dispose() {
    this.worker.terminate()
    this.map.dispose()
  }
}
