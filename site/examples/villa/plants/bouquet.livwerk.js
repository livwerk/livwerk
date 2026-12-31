import { livwerk, solid } from "livwerk"
import { add, cross, dice, mix, mul, sub, unit } from "../lib/mesh.livwerk.js"
import { clay, curve, send, stalk } from "./leafage.livwerk.js"

const { sin, cos, PI, max, min } = Math

const leaf = (m, at, dir, face, long, wide, tone, cup = 0.25) => {
  const y = unit(dir), x = unit(cross(y, face), [1, 0, 0]), z = cross(x, y), rows = 6, rings = []
  for (let i = 0; i <= rows; i++) {
    const t = i / rows, w = long * wide * 0.5 * sin(PI * min(0.999, max(0.02, t ** 0.85))) ** 0.8, c = add(add(at, y, t * long), z, -0.22 * long * t * t)
    rings.push([-1, 0, 1].map((s) => m.put(add(add(c, x, s * w), z, s ? cup * w : 0), [0, 0], mul(tone, s ? 1 : 1.18))))
  }
  for (let i = 0; i < rows; i++) for (let k = 0; k < 2; k++) m.tris.push([rings[i][k], rings[i][k + 1], rings[i + 1][k + 1]], [rings[i][k], rings[i + 1][k + 1], rings[i + 1][k]])
}

export const branches = (id, { count = 9, high = 0.62, spread = 0.3, leafLong = 0.06, tones = [[0.1, 0.15, 0.09], [0.19, 0.24, 0.15]], seed = 3 } = {}) => {
  const m = clay(), r = dice(seed), q = () => r() * 2 - 1
  for (let i = 0; i < count; i++) {
    const a = i * 2.4 + 0.5 * q(), out = spread * (0.35 + 0.65 * Math.sqrt((i + 0.5) / count)), top = high * (1.05 - 0.45 * (out / spread) + 0.18 * q()), path = curve([[0.012 * cos(a), 0, 0.012 * sin(a)], [out * 0.2 * cos(a), top * 0.4, out * 0.2 * sin(a)], [out * 0.62 * cos(a + 0.1 * q()), top * 0.8, out * 0.62 * sin(a)], [out * cos(a), top, out * sin(a)]], 6)
    stalk(m, path, (t) => 0.0026 - 0.0015 * t, 6, () => [0.12, 0.1, 0.055])
    for (let k = 7; k < path.length; k++) for (const s of [-1, 1]) {
      const way = unit(sub(path[k], path[k - 1])), side = unit(cross(way, [0.2, 0.3, 1])), b = cross(way, side), e = k * 1.3 + (s > 0 ? 0 : PI), d = add(add(mul(way, 0.55), mul(side, cos(e)), 0.95), b, 0.95 * sin(e))
      leaf(m, path[k], d, add(way, [0.4 * q(), 0.4 * q(), 0.4 * q()]), leafLong * (0.75 + 0.5 * r()) * (1.1 - 0.5 * (k / path.length)), 0.5, mul(mix(tones[0], tones[1], r()), 0.85 + 0.3 * r()))
    }
  }
  livwerk.mat.set({ name: "sprigLeaf", color: "#ffffff", two_sided: true, set: { "surf.rough": 0.5, "surf.trans": 0.3, "surf.trans_color": "#93b060" } })
  return solid(send(id, m, "sprigLeaf", 60))
}

let card
export const sprigCard = () => card ??= (() => {
  livwerk.mat.set({ name: "sprigInk", color: "#ffffff", two_sided: true, set: { "surf.rough": 0.6 } })
  const ids = [0, 1, 2, 3].map((k) => {
    const m = clay(), r = dice(60 + k), q = () => r() * 2 - 1
    const run = (from, dir, long, n, thick) => {
      const path = curve([from, add(from, [dir[0] * 0.5 + 0.05 * q(), dir[1] * 0.55, 0.03 * q()], long), add(from, [dir[0] * 1.05, dir[1] * 1.05, 0.05 * q()], long)], 8)
      stalk(m, path, (t) => thick * (1 - 0.7 * t), 5, () => [0.11, 0.085, 0.05])
      for (let i = 1; i <= n; i++) { const at = path[Math.min(path.length - 1, Math.round((i / n) * (path.length - 1)))], s = i % 2 ? 1 : -1, a = s * (0.6 + 0.5 * r()), d = [dir[0] * cos(a) - dir[1] * sin(a), dir[0] * sin(a) + dir[1] * cos(a), 0.3 * q()], tone = mul(mix([0.13, 0.2, 0.08], [0.27, 0.36, 0.16], r()), 0.8 + 0.4 * r()); leaf(m, at, i === n ? dir : d, [0.3 * q(), 0.3 * q(), 1], 0.17 * (0.8 + 0.4 * r()), 0.46, tone) }
    }
    run([0, 0, 0], [0.04 * q(), 1, 0], 0.82, 17, 0.011)
    for (let i = 0; i < 5; i++) { const s = i % 2 ? 1 : -1, l = unit([s * (0.75 + 0.2 * r()), 0.8, 0]); run([0, 0.12 + i * 0.12, 0], l, 0.42 - 0.04 * i, 10, 0.007) }
    return send("sprigCell" + k, m, "sprigInk", 60)
  })
  const c = livwerk.bake.card({ into: "sprigCard", size: 512, maps: 1024, cols: 2, shade: 0.4, cells: ids.map((id) => ({ ids: [id], from: "front" })), cut: 0.35 })
  livwerk.mesh.delete({ ids })
  livwerk.mat.set({ name: "sprigCard", set: { "surf.trans": 0.35, "surf.trans_color": "#94b44c" } })
  return c
})()
