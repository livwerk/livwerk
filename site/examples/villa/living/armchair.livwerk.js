import { group, lathe, look, tube } from "livwerk"
import { curve2, grid, join, noise, skin, smooth } from "../lib/mesh.livwerk.js"
import { brass, bronzeTurned } from "../stock.livwerk.js"

const { sin, cos, abs, sign, max, min, PI } = Math
export const velvet = look({ name: "velvetGreen", color: "#1c3a2c", rough: 0.88, sheen: [0.09, 0.15, 0.115], on: [{ noise: [9, 60], color: "#28503d", mix: 0.4 }, { noise: 160, color: "#15301f", mix: 0.45 }] })

const LOW = 0.2
const crest = (e) => 0.74 - 0.13 * smooth(0.25, 1, abs(e))

export default (name = "armchair") => {
  const shell = grid(140, 40, (u, v) => {
    const raw = u * 2 - 1, e = sign(raw) * (1 - (1 - abs(raw)) ** 2), a = e * 0.735 * PI, f = v * 2 * PI, cap = max(0, (abs(e) - 0.92) / 0.08), end = max(0, 1 - cap * cap) ** 0.5
    const top = crest(e), c = cos(f), s = sin(f), th = 0.078 * max(0.02, end), hh = ((top - LOW) / 2) * (0.86 + 0.14 * end), y = (top + LOW) / 2 + sign(s) * abs(s) ** 0.36 * hh, lean = (y - 0.4) * 0.2
    const channel = c < 0 && y > 0.42 ? 0.0065 * abs(cos(a * 9)) ** 0.5 * smooth(0.42, 0.5, y) * smooth(top, top - 0.07, y) : 0
    const r = 0.36 + lean + sign(c) * abs(c) ** 0.62 * th * 0.62 - channel + 0.004 * (noise(a * 3, y * 9, 4) - 0.5)
    return [-sin(a) * r * 1.04, y, -cos(a) * r]
  }, { uv: (u, v) => [u * 1.9, v * 1.2] })
  const line = (d, h) => Array.from({ length: 61 }, (_, i) => { const e = (i / 60) * 1.78 - 0.89, a = e * 0.735 * PI, y = crest(e) + h, r = 0.36 + (y - 0.4) * 0.2 + d; return [-sin(a) * r * 1.04, y, -cos(a) * r] })
  const seat = join([1, -1].map((s) => grid(96, 18, (u, v) => {
    const a = u * 2 * PI, q = sin((v * PI) / 2), front = max(0, cos(a)), base = 0.292 + 0.075 * front ** 1.6, x = sin(a) * base * 1.03 * q, z = cos(a) * base * q + 0.03, dome = max(0, 1 - q ** 5) ** 0.5
    const dip = s > 0 ? 0.02 * Math.exp(-((x / 0.17) ** 2 + ((z - 0.02) / 0.17) ** 2)) : 0
    return [x, 0.385 + s * 0.082 * dome - dip + (s > 0 ? 0.005 * (noise(x * 9, z * 9, 2) - 0.5) : 0), z]
  }, { flip: s < 0, uv: (u, v) => [sin(u * 2 * PI) * v * 0.33, cos(u * 2 * PI) * v * 0.33] })))
  const welt = Array.from({ length: 80 }, (_, i) => { const a = (i / 80) * 2 * PI, base = 0.292 + 0.075 * max(0, cos(a)) ** 1.6 + 0.002; return [sin(a) * base * 1.03, 0.385, cos(a) * base + 0.03] })
  const bolster = grid(60, 24, (u, v) => {
    const t = u * 2 - 1, a = v * 2 * PI, k = max(0, 1 - abs(t) ** 5) ** 0.5, y = 0.52 + 0.105 * k * sin(a), z = -0.185 + 0.055 * k * cos(a) + 0.12 * (1 - cos(t * 1.1))
    return [t * 0.225, y, z - 0.03 * sin(a)]
  }, { uv: (u, v) => [u * 0.46, v * 0.6] })
  const plinth = (r, y0, y1, mat, id) => lathe(id, { profile: [{ radius: 0, height: y0 }, { radius: r - 0.004, height: y0 }, { radius: r, height: y0 + 0.004 }, { radius: r, height: y1 - 0.004 }, { radius: r - 0.004, height: y1 }, { radius: 0, height: y1 }], mat, segs: 96 })
  return group(name, [
    skin("shell", shell, velvet, 80), skin("seat", seat, velvet, 80), skin("bolster", bolster, velvet, 80),
    tube("seatWelt", { path: welt, section: 0.0038, loop: true, mat: brass }),
    tube("crestWelt", { path: curve2(line(0.037, -0.02), 1), radius: 0.0032, segs: 8, mat: brass }),
    skin("skirt", grid(96, 1, (u, v) => { const a = u * 2 * PI; return [sin(a) * 0.335 * 1.04, 0.06 + 0.285 * v, cos(a) * 0.335] }, { uv: (u, v) => [u * 2.1, v * 0.285] }), velvet),
    skin("underside", grid(72, 1, (u, v) => { const a = u * 2 * PI, q = 0.285 + 0.05 * v; return [sin(a) * q * 1.04, 0.055 + 0.006 * v, cos(a) * q] }), velvet),
    skin("deck", grid(72, 1, (u, v) => { const a = u * 2 * PI, q = 0.335 * (1 - v); return [sin(a) * q * 1.04, 0.345, cos(a) * q] }, { flip: true }), velvet), plinth(0.3, 0.012, 0.062, bronzeTurned, "plinth"), plinth(0.285, 0, 0.012, bronzeTurned, "glide"),
  ])
}
void min
