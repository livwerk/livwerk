import * as T from 'three/webgpu'
import type { Sketch } from './format'

const DROP = 2

export function rough({ n, high, size }: Sketch, x: number, z: number) {
  const u = Math.min(n - 1e-3, Math.max(0, (size / 2 - x) * n / size)), v = Math.min(n - 1e-3, Math.max(0, (z + size / 2) * n / size)), s = u % 1, t = v % 1, k = (v | 0) * (n + 1) + (u | 0), l = k + n + 1
  return ((high[k]! * (1 - s) + high[k + 1]! * s) * (1 - t) + (high[l]! * (1 - s) + high[l + 1]! * s) * t) / 10
}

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
    return Math.max(Math.abs(x), Math.abs(z)) < this.sketch.size / 2 ? rough(this.sketch, x, z) : -Infinity
  }

  dispose() {
    this.mesh.geometry.dispose()
    this.mesh.material.dispose()
  }
}
