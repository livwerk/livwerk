import { group, livwerk, look, solid } from "livwerk"
import { add, dice, mix, smooth } from "../lib/mesh.livwerk.js"
import { clay, curve, send, shoot, stalk } from "./leafage.livwerk.js"

const { sin, cos, PI, round } = Math
const PLANS = {
  tall: { trunk: [[0, -0.06, 0], [-0.03, 0.32, 0.02], [0.03, 0.75, -0.03], [0, 1.15, 0]], w: [0.034, 0.014], arms: [[0.3, 0.5, 0.24, 0.42], [0.45, 2.8, 0.26, 0.44], [0.6, 5, 0.24, 0.42], [0.76, 1.3, 0.21, 0.4], [0.9, 3.6, 0.17, 0.38], [1, 5.4, 0.05, 0.44]], leaf: { from: 0.3, gap: 0.06, size: 0.16, tip: 4 } },
  open: { trunk: [[0, -0.06, 0], [0.012, 0.12, 0.01], [-0.01, 0.3, -0.02]], w: [0.03, 0.02], arms: [[0.55, 0.6, 0.23, 0.42], [0.8, 2.9, 0.19, 0.5], [0.95, 4.7, 0.23, 0.45], [1, 1.7, 0.09, 0.63]], leaf: { from: 0.5, gap: 0.055, size: 0.15, tip: 4 } },
}

export default (kind = "braided", seed = 5) => {
  const r = dice(seed), q = () => r() * 2 - 1, wood = clay(), green = clay(), stems = clay(), id = "pachira" + kind + seed
  const old = (t) => mix([0.9, 0.84, 0.76], [0.66, 0.86, 0.48], smooth(0.3, 1, t)), fresh = (t) => mix([0.66, 0.86, 0.48], [0.55, 0.92, 0.34], t)
  const limb = (path, w0, w1, o) => shoot(wood, green, stems, curve(path, 6), w0, w1, fresh, o, r)
  const rise = (from, a, out, high) => [from, add(from, [sin(a) * out * 0.85, high * 0.3, cos(a) * out * 0.85]), add(from, [sin(a) * out * 0.95 + 0.03 * q(), high * 0.68, cos(a) * out * 0.95 + 0.03 * q()]), add(from, [sin(a) * out + 0.05 * q(), high, cos(a) * out + 0.05 * q()])]
  if (kind === "braided") for (const k of [0, 1, 2]) {
    const pts = Array.from({ length: 49 }, (_, i) => { const t = i / 48, a = 2 * PI * (1.3 * t + k / 3), w = 0.029 - 0.009 * t + 0.026 * (1 - smooth(0, 0.16, t)); return [w * sin(a) + 0.02 * sin(2.4 * t), -0.06 + 0.8 * t, 0.7 * w * sin(2 * a + 0.4) + 0.04 * cos(a) * (1 - smooth(0, 0.2, t))] })
    stalk(wood, pts, (t) => 0.019 - 0.0065 * t + 0.009 * (1 - smooth(0, 0.18, t)) + 0.0012 * sin(t * 34 + k), 18, old, { bump: 0.1 })
    const a = k * 2.1 + 0.5
    limb(rise(pts[48], a, 0.07 + 0.04 * r(), [0.17, 0.29, 0.41][k]), 0.0115, 0.0045, { from: 0.12, gap: 0.052, size: 0.15, tip: 3 })
    if (k < 2) limb(rise(pts[46], a + 2.6, 0.12, 0.13), 0.0075, 0.004, { from: 0.45, gap: 0.05, size: 0.14, tip: 3 })
  } else {
    const plan = PLANS[kind], line = curve(plan.trunk, 12)
    stalk(wood, line, (t) => plan.w[0] + (plan.w[1] - plan.w[0]) * t ** 0.7 + 0.45 * plan.w[0] * (1 - smooth(0, 0.2, t)) + 0.0014 * sin(t * 30), 18, old, { bump: 0.1 })
    for (const [t, a, out, high] of plan.arms) limb(rise(line[round(t * (line.length - 1))], a, out, high), 0.62 * plan.w[1] + 0.002, 0.0042, plan.leaf)
  }
  const bark = look({ name: "pachiraBark", color: "#8d8468", rough: 0.85, on: [{ noise: [10, 26], color: "#a29a7c", amount: 0.5, mix: 0.6 }, { noise: [14, 190], color: "#6f6650", amount: 0.45, mix: 0.45, bump: 1 }] })
  livwerk.mat.set({ name: "leafStem", color: "#ffffff", set: { "surf.rough": 0.5 } })
  return group(id, [solid(send(id + "Wood", wood, bark.mat, 80)), solid(send(id + "Stem", stems, "leafStem", 180)), solid(send(id + "Leaf", green, "palmLeaf", 70))])
}
