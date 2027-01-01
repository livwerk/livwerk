import * as T from 'three'
import type { Turf } from './grass'
import type { Setting } from './setting'

const fade = (t: number) => t * t * (3 - 2 * t)
const hash = (x: number, y: number) => {
  let h = Math.imul(x, 0x8da6b343) ^ Math.imul(y, 0xd8163841)
  h = Math.imul(h ^ h >>> 15, 0x2c1b3c6d)
  return ((h ^ h >>> 12) >>> 0) / 2 ** 32
}

export function rolling(x: number, y: number) {
  const a = Math.floor(x), b = Math.floor(y), u = fade(x - a), v = fade(y - b)
  return (hash(a, b) * (1 - u) + hash(a + 1, b) * u) * (1 - v) + (hash(a, b + 1) * (1 - u) + hash(a + 1, b + 1) * u) * v
}

export function lawn(s: NonNullable<Setting['turf']>, base: number, root: T.Object3D): Turf {
  const boxes: T.Box3[] = []
  root.traverse(o => {
    if (!(o instanceof T.Mesh)) return
    const box = new T.Box3().setFromObject(o)
    if (box.min.y < base + 0.25) boxes.push(box.expandByScalar(0.04))
  })
  const fresh = new T.Color(s.color).getRGB({ r: 0, g: 0, b: 0 }, T.SRGBColorSpace), dry = new T.Color(s.dry).getRGB({ r: 0, g: 0, b: 0 }, T.SRGBColorSpace)
  return {
    height: s.height,
    fill({ x, z, step, n }, { height, cover, tint }) {
      const near = boxes.filter(b => b.max.x > x && b.min.x < x + step * n && b.max.z > z && b.min.z < z + step * n)
      for (let j = 0, i = 0; j < n; j++) for (let k = 0; k < n; k++, i++) {
        const px = x + k * step, pz = z + j * step
        const wide = rolling(px * 0.07, pz * 0.07) * 0.65 + rolling(px * 0.31 + 9, pz * 0.31) * 0.35
        const held = near.some(b => px > b.min.x && px < b.max.x && pz > b.min.z && pz < b.max.z)
        height[i] = base
        cover[i] = held ? 0 : s.density * (0.55 + 0.6 * wide)
        const t = T.MathUtils.smoothstep(wide, 0.35, 0.8)
        tint[i * 4] = 255 * (fresh.r + (dry.r - fresh.r) * t)
        tint[i * 4 + 1] = 255 * (fresh.g + (dry.g - fresh.g) * t)
        tint[i * 4 + 2] = 255 * (fresh.b + (dry.b - fresh.b) * t)
        tint[i * 4 + 3] = 255
      }
    },
  }
}
