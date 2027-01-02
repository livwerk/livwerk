import { crowd, look, solid } from "livwerk"
import { dice, fbm, grid, join, noise, skin, smooth } from "../lib/mesh.livwerk.js"
import { sea, shoreAt } from "../plan.livwerk.js"

const { sin, cos, PI, hypot, max, min, exp, abs } = Math
export const groundAt = (x, z) => {
  const d = z - shoreAt(x) - 1.3 * fbm(x * 0.31, 1.7, 4), flat = -0.08 + 1.4 * (fbm(x * 0.05, z * 0.05) - 0.5) * smooth(24, 60, hypot(x - 2, z + 6)) + smooth(34, 160, abs(x)) * (4 + 26 * fbm(x * 0.012, z * 0.012, 5)) * smooth(30, -60, d)
  const top = flat - (0.25 + 0.7 * fbm(x * 0.27, 5.1, 12)) * smooth(-1.5, 0.35, d) ** 1.6
  if (d < 0) return top
  const t = min(1, d / (8 + 11 * fbm(x * 0.045, 3.1, 9)))
  return top + (sea - 3 - top) * t ** 1.2 + (fbm(x * 0.22, z * 0.3, 2) - 0.5) * 4 * smooth(0, 4, d)
}
const covered = (x, z) => x > -13.05 && x < 14.05 && z > -9 && z < 20.85

const xs = [], zs = []
for (let x = -90; x < 90; x += abs(x) < 30 ? 0.5 : 2.5) xs.push(x)
for (let z = -30; z < 60; z += z > 14 && z < 34 ? 0.45 : 1.5) zs.push(z)
const turfAt = (x, z) => {
  const i = xs.findLastIndex((v) => v <= x), j = zs.findLastIndex((v) => v <= z), [a, b, c, d] = [xs[i], xs[i + 1], zs[j], zs[j + 1]], u = (x - a) / (b - a), v = (d - z) / (d - c), p = groundAt(a, d), q = groundAt(b, c)
  return u > v ? p + (groundAt(b, d) - p) * (u - v) + (q - p) * v : p + (groundAt(a, c) - p) * (v - u) + (q - p) * u
}

export const lawn = () => {
  const m = { pos: [], uv: [], color: null, tris: [] }, rocks = { pos: [], uv: [], color: null, tris: [] }
  const cell = (into, a, b, c, d) => { const n = into.pos.length; for (const [x, z] of [[a, d], [b, d], [b, c], [a, c]]) { into.pos.push([x, groundAt(x, z), z]); into.uv.push([x, z]) } into.tris.push(n, n + 1, n + 2, n, n + 2, n + 3) }
  for (let i = 0; i + 1 < xs.length; i++) for (let j = 0; j + 1 < zs.length; j++) { const x = (xs[i] + xs[i + 1]) / 2, z = (zs[j] + zs[j + 1]) / 2; if (!covered(x, z)) cell(z - shoreAt(x) > 0.4 ? rocks : m, xs[i], xs[i + 1], zs[j], zs[j + 1]) }
  const turf = look({ name: "turf", color: "#3a4622", rough: 0.98, tile: 5.2, size: 1024, on: [{ noise: 900, color: "#4d5328", mix: 0.7 }, { noise: 220, color: "#2c3819", mix: 0.6 }, { noise: 35, color: "#525c2c", mix: 0.5, bump: 8 }] })
  skin("cliffside", rocks, look({ name: "cliff", color: "#7d6a55", rough: 0.95, tile: 8, on: [{ noise: [900, 240], color: "#5d4d3d", mix: 0.6, bump: 40 }] }), 60)
  return skin("lawn", m, turf, 80)
}

const tuft = (seed) => {
  const r = dice(seed), pos = [], tris = [], color = []
  for (let i = 0; i < 34; i++) {
    const a = r() * 2 * PI, q = 0.075 * Math.sqrt(r()), h = 0.035 + 0.05 * r(), w = 0.0022, lean = 0.6 * h * r(), b = r() * 2 * PI, x = q * cos(a), z = q * sin(a), k = 0.75 + 0.5 * r(), tone = [0.3 * k, 0.4 * k, 0.13 * k], n = pos.length
    pos.push([x - w * sin(b), 0, z + w * cos(b)], [x + w * sin(b), 0, z - w * cos(b)], [x + 0.4 * lean * cos(b) + w * 0.7 * sin(b), h * 0.6, z + 0.4 * lean * sin(b) - w * 0.7 * cos(b)], [x + 0.4 * lean * cos(b) - w * 0.7 * sin(b), h * 0.6, z + 0.4 * lean * sin(b) + w * 0.7 * cos(b)], [x + lean * cos(b), h, z + lean * sin(b)])
    color.push(...[0.6, 0.6, 0.95, 0.95, 1.2].map((f) => tone.map((v) => min(1, v * f))))
    tris.push(n, n + 1, n + 2, n, n + 2, n + 3, n + 3, n + 2, n + 4)
  }
  return solid("tuft" + seed, { pos, tris, color, crease: 180 }, { mat: look({ name: "grassBlade", color: "#ffffff", rough: 0.75, two_sided: true, soft: 0.4, soft_color: "#a5b84a" }) })
}
export const grass = (area, count) => {
  const [x0, x1, z0, z1] = area, r = dice(77), list = []
  for (let i = 0; i < count; i++) { const x = x0 + (x1 - x0) * r(), z = z0 + (z1 - z0) * r(); if (!covered(x, z) && z < shoreAt(x) + 0.5) list.push({ at: [x, turfAt(x, z) - 0.004, z], spin: 360 * r(), scale: 0.8 + 0.7 * r(), kind: Math.floor(4 * r()) }) }
  return crowd("grass", [1, 2, 3, 4].map(tuft), list.filter(({ at: [x, , z] }) => z < shoreAt(x) - 0.1 && !(x > -13.2 && x < 14.2 && z < 21.1)))
}

const isle = (cx, cz, r, tall, seed, turn) => {
  const c = cos(turn), s = sin(turn), ridge = (x, y, k) => { let f = 1, a = 0.5, t = 0, w = 1; for (let i = 0; i < 5; i++) { const n = (1 - abs(2 * noise(x * f, y * f, k + i * 7) - 1)) ** 2 * w; w = min(1, n * 1.8); t += n * a; f *= 2.1; a *= 0.5 } return t }
  return grid(160, 90, (u, v) => {
    const a = (u * 2 - 1) * r * 1.25, b = (1 - v * 2) * r * 0.72, x = cx + a * c - b * s, z = cz + a * s + b * c, q = hypot(a / r, b / (r * 0.52)) + 0.5 * (fbm((x / r) * 2.2 + seed, (z / r) * 2.2, seed) - 0.5), w = smooth(1, 0.12, q), peak = 0.42 + 0.58 * exp(-(((a / r + 0.22) / 0.34) ** 2)) + 0.3 * exp(-(((a / r - 0.5) / 0.2) ** 2))
    return [x, sea - 6 + (tall + 6) * (0.075 * smooth(1, 0.9, q) + 0.92 * w * peak * (0.35 + ridge((x / r) * 1.7 + seed, (z / r) * 1.7, seed))), z]
  }, { uv: (u, v) => [u * r * 2.5, v * r * 1.44] })
}
export const islands = () => {
  const far = (name, color, list) => skin(name, list.map((a) => isle(...a)), look({ name, color, rough: 1 }), 60)
  far("islandNear", "#6f8590", [[-980, 2500, 420, 170, 3, 0.35], [-1500, 2900, 240, 90, 8, -0.2]])
  far("islandMid", "#8ea3b0", [[1300, 3900, 760, 280, 14, -0.3], [420, 5200, 420, 130, 22, 0.1]])
  far("islandFar", "#a9bac6", [[-150, 6800, 900, 260, 31, 0], [3300, 7400, 1500, 420, 40, 0.1]])
}
export const ocean = () => {
  const rings = [0, 60, 200, 700, 2400, 9000, 30000, 90000]
  const m = join(rings.slice(1).map((R, i) => grid(64, 1, (u, v) => { const a = u * 2 * PI, q = rings[i] + (R - rings[i]) * v; return [sin(a) * q, sea, cos(a) * q] }, { flip: true, uv: (u, v) => { const a = u * 2 * PI, q = rings[i] + (R - rings[i]) * v; return [sin(a) * q, cos(a) * q] } })))
  return skin("ocean", m, look({ name: "ocean", color: "#1b4a5e", rough: 0.2, tile: 90, on: [{ noise: [5200, 1700], color: "#245a6c", mix: 0.6, bump: 260 }, { noise: [1700, 700], bump: 70 }] }), 60)
}
void max
