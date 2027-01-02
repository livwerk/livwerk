import { group, lathe, look, torus } from "livwerk"
import { curve2, dice, grid, join, noise, placed, pose, skin, turned } from "../lib/mesh.livwerk.js"
import { span } from "../lib/parts.livwerk.js"
import { blackStone, paint } from "../stock.livwerk.js"

const { sin, cos, PI, abs } = Math
const BOWL = curve2([[0.001, 0.4], [0.2, 0.403], [0.36, 0.43], [0.49, 0.505], [0.56, 0.62], [0.582, 0.735]], 8)
const HOOD = curve2([[0.582, 1.1], [0.568, 1.2], [0.51, 1.32], [0.4, 1.445], [0.27, 1.565], [0.175, 1.7], [0.128, 1.86], [0.112, 2.05]], 8)

const billet = (r, l, seed) => {
  const side = grid(28, 20, (u, v) => { const a = u * 2 * PI, q = r * (0.88 + 0.14 * noise(cos(a) * 2 + seed, sin(a) * 2, v * 2.4) + 0.1 * noise(cos(a) * 7, sin(a) * 7 + seed, v * 9)); return [cos(a) * q, (v - 0.5) * l, sin(a) * q + 0.05 * l * sin(v * 3 + seed)] }, { flip: true, uv: (u, v) => [u * 0.3, v * l] })
  const caps = [-1, 1].map((s) => grid(28, 3, (u, v) => { const a = u * 2 * PI, e = s > 0 ? 1 : 0, q = r * (0.88 + 0.14 * noise(cos(a) * 2 + seed, sin(a) * 2, e * 2.4) + 0.1 * noise(cos(a) * 7, sin(a) * 7 + seed, e * 9)) * (1 - v); return [cos(a) * q, (s * l) / 2 + s * 0.003 * v, sin(a) * q + 0.05 * l * sin((s > 0 ? 1 : 0) * 3 + seed)] }, { flip: s > 0, uv: (u, v) => [u * 0.3, v * r] }))
  return { side, caps }
}

const flame = (h, r, seed) => grid(20, 26, (u, v) => {
  const a = u * 2 * PI, w = r * (1 - v) ** 0.75 * (0.55 + 1.5 * v ** 0.55 * (1 - v)), sway = 0.055 * h * v ** 1.4
  return [cos(a) * w + sway * 4 * (noise(v * 3.2 + seed, seed) - 0.5) * 2, h * v, sin(a) * w * 0.7 + sway * 4 * (noise(v * 3.2, seed + 9) - 0.5) * 2]
}, { flip: true })

export default (name = "hearth") => {
  const t = 0.014, steel = paint.steelBlack, soot = paint.soot, r = dice(4), parts = []
  parts.push(skin("bowl", [turned(BOWL, { segs: 120 }), turned([[0.582, 0.735], [0.584, 0.742], [0.58, 0.748], [0.57, 0.748], [0.566, 0.742], [0.566, 0.735]], { segs: 120 })], steel, 40))
  parts.push(skin("bowlInside", turned(BOWL.map(([q, y]) => [Math.max(0.001, q - t), y + t]).reverse(), { segs: 120 }), soot, 40))
  parts.push(skin("hood", [turned([...HOOD, [0.11, 2.3], [0.11, 6.74]], { segs: 120 }), turned([[0.566, 1.1], [0.566, 1.093], [0.57, 1.088], [0.58, 1.088], [0.584, 1.093], [0.582, 1.1]], { segs: 120 })], steel, 40), lathe("flueCollar", { profile: [[0.106, 6.736], [0.19, 6.736], [0.19, 6.751], [0.106, 6.751]].map(([radius, height]) => ({ radius, height })), mat: steel, segs: 72 }))
  parts.push(skin("hoodInside", turned(HOOD.map(([q, y]) => [Math.max(0.001, q - t), y]).reverse(), { segs: 120 }), soot, 40))
  parts.push(skin("screen", [turned([[0.582, 0.742], [0.584, 0.92], [0.582, 1.095]], { segs: 90, arc: 215 }), turned([[0.566, 1.095], [0.568, 0.92], [0.566, 0.742]], { segs: 90, arc: 215 })], steel, 40))
  for (const y of [2.32, 4.52]) parts.push(torus("flueRing", { radius: 0.1105, tube: 0.005, mat: steel }).center([0, y, 0]))
  const ash = (x, z) => { const v = Math.hypot(x, z) / 0.545; return 0.555 + 0.05 * (1 - v) ** 2 + 0.024 * noise(x * 13, z * 13, 3) + 0.045 * v ** 5 }
  parts.push(skin("ash", grid(96, 20, (u, v) => { const a = u * 2 * PI, q = 0.001 + v * 0.545, x = sin(a) * q, z = cos(a) * q; return [x, ash(x, z), z] }, { flip: true }), look({ name: "ash", color: "#77736c", rough: 0.98, on: [{ noise: 14, color: "#4b4844", mix: 0.6 }] })))
  const hot = [], cold = []
  for (let i = 0; i < 70; i++) { const a = r() * 6.28, q = 0.3 * Math.sqrt(r()), s = 0.014 + 0.026 * r(), lump = grid(8, 6, (u, v) => { const b = u * 2 * PI, c = v * PI, k = s * (0.75 + 0.4 * noise(cos(b) * 2 + i, sin(b) * 2, v * 3)); return [sin(c) * cos(b) * k, cos(c) * k * 0.7, sin(c) * sin(b) * k] }); (r() < 0.45 ? hot : cold).push(placed(lump, { at: [sin(a) * q, ash(sin(a) * q, cos(a) * q) + 0.2 * s + 0.004 * r(), cos(a) * q], yaw: r() * 360 })) }
  parts.push(skin("embers", hot, look({ name: "embers", color: "#3a1408", rough: 0.9, glow: { color: "#ff5a1c", power: 5 } }), 40), skin("coals", cold, look({ name: "coals", color: "#1a1614", rough: 0.95 }), 40))
  const logs = [[-0.05, 0.642, 0.09, 12, 88, 0.05, 0.56], [0.03, 0.645, -0.1, -16, 92, 0.046, 0.54], [0, 0.735, 0, 74, 82, 0.044, 0.5], [0.09, 0.79, 0.05, -48, 66, 0.036, 0.42], [-0.11, 0.78, -0.02, 128, 68, 0.034, 0.4]].map(([x, y, z, yaw, tilt, rad, long], i) => { const b = billet(rad, long, i * 2 + 1), f = pose({ at: [x, y, z], yaw, roll: tilt }); return join([placed(b.side, f), ...b.caps.map((c) => placed(c, f))]) })
  parts.push(skin("burningLogs", logs, look({ name: "charredBark", color: "#241a14", rough: 0.95, on: [{ noise: [8, 60], color: "#0d0a08", mix: 0.7, bump: 2 }, { noise: 30, color: "#4a3a30", mix: 0.35, amount: 0.4 }] }), 60))
  const outer = [], core = []
  for (let i = 0; i < 9; i++) { const a = i * 2.4, q = 0.03 + 0.13 * Math.sqrt(i / 9), h = 0.42 * (1 - 0.5 * (i / 9)) * (0.8 + 0.4 * r()), at = [cos(a) * q, 0.69 + 0.02 * r(), sin(a) * q]; outer.push(placed(flame(h, 0.062, i * 3.3), { at })); core.push(placed(flame(h * 0.62, 0.034, i * 3.3), { at })) }
  parts.push(skin("flameOuter", outer, look({ name: "flameOuter", color: "#ff9a3c", rough: 1, alpha: 0.32, glow: { color: "#ff7a22", power: 7 } }), 80), skin("flameCore", core, look({ name: "flameCore", color: "#ffd890", rough: 1, alpha: 0.6, glow: { color: "#ffc46a", power: 11 } }), 80))
  const plate = lathe("hearthPlate", { profile: [{ radius: 0, height: 0.001 }, { radius: 0.915, height: 0.001 }, { radius: 0.92, height: 0.006 }, { radius: 0.92, height: 0.02 }, { radius: 0.915, height: 0.025 }, { radius: 0, height: 0.025 }], segs: 128 })
  plate.material = blackStone.cut({ w: 1.86, h: 0.03, d: 1.86, mm: 1 }).polish(0.5)
  parts.push(plate)
  return group(name, parts)
}

export const logRack = () => {
  const m = paint.steelBlack, bars = [], r = dice(8), set = [], sides = [], ends = []
  for (const x of [-0.42, 0.42]) { for (const z of [-0.13, 0.13]) bars.push(span("post", [x - 0.008, 0, z - 0.008], [x + 0.008, 0.84, z + 0.008], m)); for (const y of [0.05, 0.83]) bars.push(span("tie", [x - 0.008, y - 0.008, -0.13], [x + 0.008, y + 0.008, 0.13], m)) }
  for (const y of [0.05, 0.83]) for (const z of [-0.13, 0.13]) bars.push(span("rail", [-0.42, y - 0.008, z - 0.008], [0.42, y + 0.008, z + 0.008], m))
  for (let i = 0, miss = 0; i < 120 && miss < 14; i++) {
    const q = 0.036 + 0.021 * r()
    let best
    for (let k = 0; k <= 60; k++) { const x = -0.404 + q + ((0.808 - 2 * q) * k) / 60; let y = 0.059 + q; for (const o of set) { const dx = abs(o.x - x), s = o.q + q; if (dx < s) y = Math.max(y, o.y + Math.sqrt(s * s - dx * dx)) } if (!best || y < best.y - 1e-6) best = { x, y } }
    if (best.y + q > 0.78) { miss++; continue }
    set.push({ ...best, q })
    const b = billet(q * 1.02, 0.3 * (0.93 + 0.08 * r()), i * 1.7), f = pose({ at: [best.x, best.y, 0.022 * (r() - 0.5)], pitch: 90, yaw: 1.6 * (r() - 0.5) })
    sides.push(placed(b.side, f)); ends.push(...b.caps.map((c) => placed(c, f)))
  }
  return group("logRack", [...bars, skin("logBark", sides, look({ name: "logBark", color: "#6a5642", rough: 0.95, on: [{ noise: [7, 70], color: "#3c2f24", mix: 0.65, bump: 1.6 }, { noise: 40, color: "#8d8069", mix: 0.35 }] }), 60), skin("logEnds", ends, look({ name: "logEnds", color: "#c39a68", rough: 0.85, on: [{ noise: [220, 5], color: "#9b7244", mix: 0.5 }] }), 40)])
}
