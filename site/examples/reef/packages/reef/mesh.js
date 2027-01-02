import { group, livwerk, rand, solid } from "livwerk"

const { abs, cos, floor, hypot, max, min, PI, round, sin } = Math
export const add = (a, b, k = 1) => [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
export const mix = (a, b, t) => a.map((x, i) => x + (b[i] - x) * t)
export const scale = (a, k) => a.map((x) => x * k)
export const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
export const unit = (a) => { const l = hypot(...a); return l > 1e-9 ? a.map((x) => x / l) : [0, 1, 0] }
export const smooth = (a, b, x) => { const t = min(1, max(0, (x - a) / (b - a))); return t * t * (3 - 2 * t) }
export const linear = (hex) => [1, 3, 5].map((i) => { const v = parseInt(hex.slice(i, i + 2), 16) / 255; return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4 })
export const dice = (seed) => { let n = seed * 7919 + 31; const roll = () => rand(n++); return { roll, both: (k = 1) => (roll() * 2 - 1) * k, between: (a, b) => a + (b - a) * roll() } }

const spot = (x, y, z) => rand(x * 1619 + y * 31337 + z * 6971 + 1013)
export const noise = (x, y, z) => {
  const [i, j, k] = [floor(x), floor(y), floor(z)], [u, v, w] = [x - i, y - j, z - k].map((t) => t * t * (3 - 2 * t))
  const e = (a, b, t) => a + (b - a) * t, at = (a, b, c) => spot(i + a, j + b, k + c)
  return e(e(e(at(0, 0, 0), at(1, 0, 0), u), e(at(0, 1, 0), at(1, 1, 0), u), v), e(e(at(0, 0, 1), at(1, 0, 1), u), e(at(0, 1, 1), at(1, 1, 1), u), v), w) * 2 - 1
}
export const fbm = (x, y, z, n = 3) => { let s = 0, a = 1, t = 0; for (let i = 0; i < n; i++) { s += a * noise(x, y, z); t += a; a *= 0.5; [x, y, z] = [x * 2.03 + 5.1, y * 2.03 + 1.7, z * 2.03 + 9.2] } return s / t }

export const clay = () => {
  const m = { pos: [], color: [], sway: [], tris: [] }
  m.put = (p, c, s = [0, 0, 0]) => { m.pos.push(p); m.color.push([...c.map((x) => round(255 * min(1, max(0, x)))), 255]); m.sway.push(s); return m.pos.length - 1 }
  m.grid = (rows, cols, at, loop, flip) => {
    const first = m.pos.length, n = loop ? cols : cols + 1
    for (let j = 0; j <= rows; j++) for (let i = 0; i < n; i++) at(j / rows, i / cols, m.put)
    for (let j = 0; j < rows; j++) for (let i = 0; i < cols; i++) { const a = first + j * n + i, b = first + j * n + ((i + 1) % n), c = b + n, d = a + n; m.tris.push(...(flip ? [a, c, b, a, d, c] : [a, b, c, a, c, d])) }
    return first
  }
  m.tube = (pts, radius, sides, color, sway = () => [0, 0, 0], open) => {
    const last = pts.length - 1
    let side = unit(cross(add(pts[1], pts[0], -1), [0.31, 0.17, 0.93])), first
    for (const [i, p] of pts.entries()) {
      const way = unit(add(pts[min(i + 1, last)], pts[max(i - 1, 0)], -1)), t = i / last
      side = unit(add(side, way, -(side[0] * way[0] + side[1] * way[1] + side[2] * way[2])))
      const up = cross(way, side), r = radius(t), base = m.pos.length
      first ??= base
      for (let k = 0; k < sides; k++) { const a = (2 * PI * k) / sides; m.put(add(add(p, side, r * cos(a)), up, r * sin(a)), color(t, k), sway(t)) }
      if (i) for (let k = 0; k < sides; k++) { const q = (k + 1) % sides; m.tris.push(base - sides + k, base - sides + q, base + q, base - sides + k, base + q, base + k) }
    }
    if (open) return first
    const end = unit(add(pts[last], pts[last - 1], -1)), tip = m.put(add(pts[last], end, radius(1) * 0.7), color(1, 0), sway(1)), ring = tip - sides
    for (let k = 0; k < sides; k++) m.tris.push(ring + k, ring + ((k + 1) % sides), tip)
    return first
  }
  return m
}

let count = 0
const SKINS = {
  matte: { "surf.rough": 0.78 },
  satin: { "surf.rough": 0.42, "surf.coat": 0.28, "surf.coat_rough": 0.25 },
  thin: { "surf.rough": 0.45, "surf.trans": 0.9, "surf.trans_color": "#c8c83f" },
}
export const send = (name, parts) => group(name, parts.map(([piece, m, skin, { crease = 60, sway = false, glow = 0, tint = "#ffffff" } = {}]) => {
  const id = "reef-" + name + "-" + piece + "-" + ++count, mat = "reef " + skin + (glow ? " glow " + tint + " " + glow : "")
  livwerk.mat.set({ name: mat, color: "#ffffff", two_sided: true, set: { ...SKINS[skin], ...(glow && { "surf.emit_rgb": linear(tint).map((x) => x * glow) }) } })
  livwerk.mesh.raw({ id, pos: m.pos, tris: m.tris, color: m.color, mat, crease, ...(sway && { attrs: { _SWAY: m.sway } }) })
  return solid(piece, id)
}), { spots: { base: [0, 0, 0] } })

export const params = (size, color, more) => ({
  size: { value: size, min: size / 6, max: size * 8, unit: "m" }, seed: { value: 1, min: 1, max: 9999, step: 1, note: "Another number, another shape" },
  detail: { value: 1, min: 0.15, max: 4, note: "1 for a scene, 3 for a close-up, 0.2 for hundreds" }, color: { value: color, role: "body" }, ...more,
})
