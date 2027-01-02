import * as T from 'three'
import type { Patch, Turf } from './grass'
import type { Coast } from './ocean/shore'

export class Ground {
  private height: Float32Array
  private tint: Uint8Array
  private low: T.Vector2
  private step: number
  private n: number

  static of(root: T.Object3D) {
    let found: T.Mesh | undefined
    root.traverse(o => { if (o instanceof T.Mesh && !Array.isArray(o.material) && (o.material as T.Material).name === 'terrain') found ??= o })
    return found ? new Ground(found) : null
  }

  private constructor(mesh: T.Mesh) {
    mesh.updateWorldMatrix(true, false)
    const p = mesh.geometry.attributes.position!, c = mesh.geometry.attributes.color, v = new T.Vector3(), tint = new T.Color()
    const box = new T.Box3().setFromObject(mesh), wide = Math.max(box.max.x - box.min.x, box.max.z - box.min.z)
    this.n = Math.round(Math.sqrt(p.count))
    this.step = wide / (this.n - 1)
    this.low = new T.Vector2(box.min.x, box.min.z)
    this.height = new Float32Array(this.n * this.n).fill(NaN)
    this.tint = new Uint8Array(this.n * this.n * 4)
    for (let i = 0; i < p.count; i++) {
      v.fromBufferAttribute(p, i).applyMatrix4(mesh.matrixWorld)
      const x = Math.round((v.x - this.low.x) / this.step), z = Math.round((v.z - this.low.y) / this.step), k = z * this.n + x
      if (k < 0 || k >= this.height.length) continue
      this.height[k] = v.y
      if (c) tint.setRGB(c.getX(i), c.getY(i), c.getZ(i))
      const green = Math.min(1, Math.max(0, (tint.g - Math.max(tint.r * 1.02, tint.b * 1.5)) / Math.max(tint.g, 0.01) * 5))
      tint.convertLinearToSRGB()
      this.tint.set([tint.r * 255, tint.g * 255, tint.b * 255, green * 255], k * 4)
    }
    this.mend(box.min.y)
  }

  private mend(floor: number) {
    const { height: h, tint, n } = this
    for (let i = 0; i < h.length; i++) {
      if (!Number.isNaN(h[i]!)) continue
      const near = [i - 1, i + 1, i - n, i + n, i - 2, i + 2, i - 2 * n, i + 2 * n].filter(k => k >= 0 && k < h.length && !Number.isNaN(h[k]!))
      h[i] = near.length ? near.reduce((sum, k) => sum + h[k]!, 0) / near.length : floor
      if (near.length) tint.copyWithin(i * 4, near[0]! * 4, near[0]! * 4 + 4)
    }
  }

  private each({ x, z, step, n }: Patch, run: (i: number, k: number, u: number, v: number) => void) {
    for (let j = 0, i = 0; j < n; j++) for (let q = 0; q < n; q++, i++) {
      const u = (x + q * step - this.low.x) / this.step, v = (z + j * step - this.low.y) / this.step, a = Math.floor(u), b = Math.floor(v)
      run(i, a < 0 || b < 0 || a >= this.n - 1 || b >= this.n - 1 ? -1 : b * this.n + a, u - a, v - b)
    }
  }

  private at(k: number, u: number, v: number) {
    const { height: h, n } = this
    return (h[k]! * (1 - u) + h[k + 1]! * u) * (1 - v) + (h[k + n]! * (1 - u) + h[k + n + 1]! * u) * v
  }

  coast(level: number): Coast {
    return { fill: (at, { height }) => this.each(at, (i, k, u, v) => { height[i] = k < 0 ? level - 40 : this.at(k, u, v) }) }
  }

  turf(tall: number, level: number, taken: T.Box3[]): Turf {
    return {
      height: tall,
      fill: (at, { height, cover, tint }) => this.each(at, (i, k, u, v) => {
        if (k < 0) { height[i] = -1e3; cover[i] = 0; return }
        const y = height[i] = this.at(k, u, v), t = this.tint, n = this.n, far = Math.abs(this.height[k + 1]! - this.height[k]!) + Math.abs(this.height[k + n]! - this.height[k]!)
        const x = this.low.x + (k % n + u) * this.step, z = this.low.y + ((k / n | 0) + v) * this.step
        const held = taken.some(b => x > b.min.x && x < b.max.x && z > b.min.z && z < b.max.z && b.min.y < y + 0.3 && b.max.y > y - 0.2)
        cover[i] = held || y < level + 0.5 || far > this.step * 1.1 ? 0 : t[k * 4 + 3]! / 255 * 0.95
        for (let c = 0; c < 3; c++) tint[i * 4 + c] = Math.min(255, t[k * 4 + c]! * 1.16)
        tint[i * 4 + 3] = 255
      }),
    }
  }
}
