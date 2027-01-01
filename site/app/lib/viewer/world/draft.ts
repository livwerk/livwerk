import * as T from 'three/webgpu'
import type { Point } from './format'

export interface Sketch { name: string; size: number; sea?: number; start?: { eye?: Point; look?: Point }; n: number; high: number[]; tint: number[] }

const DROP = 2

export class Draft {
  readonly mesh: T.Mesh<T.BufferGeometry, T.MeshStandardNodeMaterial>

  constructor(readonly sketch: Sketch) {
    const { n, high, tint, size } = sketch, m = n + 1, at = new Float32Array(m * m * 3), colors = new Uint8Array(m * m * 4), index = new Uint32Array(n * n * 6)
    for (let k = 0; k < m * m; k++) {
      at.set([size / 2 - (k % m) * size / n, high[k]! / 10 - DROP, Math.floor(k / m) * size / n - size / 2], k * 3)
      colors.set([tint[k]! >> 16, tint[k]! >> 8 & 255, tint[k]! & 255, 255], k * 4)
    }
    for (let k = 0; k < n * n; k++) {
      const a = Math.floor(k / n) * m + k % n
      index.set([a, a + 1, a + m, a + 1, a + m + 1, a + m], k * 6)
    }
    const g = new T.BufferGeometry()
    g.setAttribute('position', new T.BufferAttribute(at, 3))
    g.setAttribute('color', new T.BufferAttribute(colors, 4, true))
    g.setIndex(new T.BufferAttribute(index, 1))
    g.computeVertexNormals()
    this.mesh = new T.Mesh(g, new T.MeshStandardNodeMaterial({ vertexColors: true, roughness: 0.95, metalness: 0 }))
    Object.assign(this.mesh, { name: 'draft', receiveShadow: true })
    this.mesh.userData.still = true
  }

  ground(x: number, z: number) {
    const { n, high, size } = this.sketch, u = (size / 2 - x) * n / size, v = (z + size / 2) * n / size, i = Math.floor(u), j = Math.floor(v)
    if (i < 0 || j < 0 || i >= n || j >= n) return -Infinity
    const at = (a: number, b: number) => high[(j + b) * (n + 1) + i + a]! / 10, s = u - i, t = v - j
    return (at(0, 0) * (1 - s) + at(1, 0) * s) * (1 - t) + (at(0, 1) * (1 - s) + at(1, 1) * s) * t
  }

  dispose() {
    this.mesh.geometry.dispose()
    this.mesh.material.dispose()
  }
}
