import { fabric, group, limb, look, tube } from "livwerk"
import { dice, fbm, grid, noise, skin, smooth } from "../lib/mesh.livwerk.js"
import { ceiling, storey } from "../plan.livwerk.js"

const { sin, cos, abs, sign, PI, min, max } = Math

export const rug = (name, w, d, { color = "#d6cbb8", edge = "#b9ab93" } = {}) => {
  const nx = Math.round(w / 0.018), nz = Math.round(d / 0.018), high = 0.014
  const top = grid(nx, nz, (u, v) => {
    const x = (u - 0.5) * w, z = (0.5 - v) * d, rim = min(1, min(min(u, 1 - u) * w, min(v, 1 - v) * d) / 0.012), carve = 1 - 0.32 * smooth(0.012, 0.0, abs(((x + 0.35 * sin(z * 2.2)) % 0.36 + 0.36) % 0.36 - 0.18))
    return [x + 0.004 * (noise(z * 9, 3) - 0.5), high * Math.sqrt(rim) * carve + 0.0035 * (noise(x * 46, z * 46) - 0.5) * rim, z + 0.004 * (noise(x * 9, 7) - 0.5)]
  }, { uv: (u, v) => [u * w, v * d], color: (u, v) => { const x = (u - 0.5) * w, z = (0.5 - v) * d, k = 0.86 + 0.18 * fbm(x * 3, z * 3, 1, 3); return [k, k, k] } })
  const yarn = look({ name: name + "Wool", color, rough: 0.96, sheen: 0.12, tile: 0.63, size: 1024, on: [{ noise: [4.1, 6], color: edge, mix: 0.55, bump: 1.4 }, { noise: 420, color: edge, mix: 0.18 }] })
  const hem = tube("hem", { path: [[-w / 2, 0.004, -d / 2], [w / 2, 0.004, -d / 2], [w / 2, 0.004, d / 2], [-w / 2, 0.004, d / 2]], section: 0.0045, loop: true, curve: false, mat: fabric({ name: "hem", color: edge, thread: 2 }).cut() })
  return group(name, [skin("pile", top, yarn, 80), hem])
}

export const drape = (name, { a, b, y0, y1, open, mat, seed = 1 }) => {
  const full = Math.hypot(b[0] - a[0], b[1] - a[1]) + 0.04, dx = (b[0] - a[0]) / (full - 0.04), dz = (b[1] - a[1]) / (full - 0.04), len = open, folds = Math.round(full * 2.8), step = 24, tall = y1 - y0, r = dice(seed), keys = Array.from({ length: 200 }, () => r()), key = (k) => keys[((k % 200) + 200) % 200]
  const soft = (at, n) => { const k = Math.floor(at), f = smooth(0, 1, at - k); return key(k + n * 23) * (1 - f) + key(k + 1 + n * 23) * f }, round = (x) => sign(x) * abs(x) ** 0.78
  const m = grid(folds * step, 60, (u, v) => {
    const t = 1 - v, at = u * folds, f = at - Math.floor(min(folds - 1e-6, at)), grow = smooth(0, 0.45, t), pinch = 1 - smooth(0.012, 0.06, (t * tall) / 3), mine = 0.35 + 1.5 * soft(at, 2)
    const ph = f * 2 * PI + (soft(at * 0.5 + 9, 3) - 0.5) * 3 * smooth(0.1, 1, t) + (noise(at * 0.7, t * 2.6, seed) - 0.5) * 2 * smooth(0, 0.7, t)
    const big = round(sin(ph)) * (0.5 + 0.5 * grow) * (1 + (mine - 0.95) * grow), low = 0.5 * sin(2 * ph + 6 * soft(at, 4)) * grow * soft(at, 5), pleat = 0.5 * round(sin(f * 2 * PI))
    const kick = smooth(0.96, 1, t), d = 0.08 * ((big + low) * (1 - pinch) + pleat * pinch) + 0.05 * t * (noise(at * 0.16, t * 1.2, seed + 5) - 0.5) + kick * 0.02 * soft(at * 1.5, 6)
    const s = u * len + 0.12 * (len / folds) * cos(ph) * grow
    return [a[0] + dx * s - dz * d, y0 + tall * v + 0.01 * kick * soft(at * 1.5, 7), a[1] + dz * s + dx * d]
  }, { uv: (u, v) => [u * full * 1.9, v * tall] })
  return skin(name, m, mat, 85)
}
export const sheer = look({ name: "sheer", color: "#f1e9dc", rough: 0.9, alpha: 0.62, two_sided: true, soft: 0.75, soft_color: "#fff3de" })
export const linenDrape = look({ name: "linenDrape", color: "#cbbca4", rough: 0.9, two_sided: true, soft: 0.45, soft_color: "#e9d3ad", on: [{ noise: [1.2, 30], color: "#b7a68b", mix: 0.4 }, { noise: [30, 1.2], color: "#d9ccb6", mix: 0.35 }] })

export const livingDrapes = (width) => [
  drape("sheerWest", { a: [-4.62, 7.62], b: [0.5, 7.62], y0: 0.006, y1: 6.776, open: width, mat: sheer, seed: 3 }),
  drape("sheerEast", { a: [5.62, 7.62], b: [0.5, 7.62], y0: 0.006, y1: 6.776, open: width, mat: sheer, seed: 8 }),
]
export const diningDrapes = () => [
  drape("diningWest", { a: [6.42, 7.62], b: [9.5, 7.62], y0: 0.006, y1: ceiling, open: 0.6, mat: linenDrape, seed: 5 }),
  drape("diningEast", { a: [12.6, 7.62], b: [9.5, 7.62], y0: 0.006, y1: ceiling, open: 0.6, mat: linenDrape, seed: 6 }),
]

export const throwBlanket = (name, mat, { w = 0.62, seat = 0.47, drop = 0.27, seed = 5 } = {}) => {
  const long = seat + drop, bow = 0.058
  const at = (u, v, up) => {
    const s = v * long, over = max(0, s - seat), hang = min(1, over / drop), x = (u - 0.5) * w * (1 - 0.05 * hang) + 0.012 * sin(s * 7 + seed)
    const e = min(1, over / 0.075) * (PI / 2), [z, y, nz, ny] = over <= 0 ? [s, 0, 0, 1] : over < 0.075 ? [seat + bow * sin(e), -bow * (1 - cos(e)), sin(e), cos(e)] : [seat + bow, -bow - (over - 0.075), 1, 0]
    let h = up + 0.012 * fbm(x * 4 + seed, s * 4, 2, 3)
    for (let i = 0; i < 5; i++) { const c = (i + 0.5) / 5 + 0.05 * sin(s * 5 + i * 2 + seed), q = (u - c) * w; h += (0.01 + 0.014 * noise(i * 1.9, seed)) * (0.55 + 0.75 * hang) * Math.exp(-((q / 0.022) ** 2)) }
    return [x, y + ny * h, z + nz * h]
  }
  const uv = (u, v) => [u * w, v * long], r = dice(seed), fringe = []
  for (let i = 0; i < 70; i++) { const u = (i + 0.5) / 70, p = at(u, 1, 0.003), l = 0.06 + 0.025 * r(); fringe.push(limb("tassel", { path: [p, [p[0] + 0.004 * (r() - 0.5), p[1] - l * 0.5, p[2] + 0.003], [p[0] + 0.012 * (r() - 0.5), p[1] - l, p[2] + 0.004 * r()]], radius: [0.0028, 0.0028, 0.001], segs: 6, mat })) }
  return group(name, [skin("cloth", [grid(70, 60, (u, v) => at(u, v, 0.011), { uv, flip: true }), grid(70, 60, (u, v) => at(u, v, 0.001), { uv })], mat, 80), ...fringe])
}
void storey
