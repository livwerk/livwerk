import { add, clay, cross, dice, linear, mix, noise, scale, send, smooth, unit } from "./mesh.js"

export const part = {
  name: "Palm",
  provide: "plant.tropical",
  note: "A ringed trunk and feathered fronds. Short for a greenhouse, tall for a beach. Carries sway data. Origin on the ground, the trunk goes a little below",
  params: {
    height: { value: 3.2, min: 0.6, max: 14, unit: "m", note: "To the top of the trunk" },
    reach: { value: 1.7, min: 0.4, max: 4.5, unit: "m", note: "Length of a frond" },
    fronds: { value: 17, min: 5, max: 36, step: 1 },
    lean: { value: 0.18, min: -0.8, max: 0.8, note: "Leans to the left, or to the right below 0" },
    detail: { value: 1, min: 0.3, max: 3 },
    seed: { value: 1, min: 1, max: 999, step: 1 },
    color: { value: "#4b7f36", role: "leaf" },
  },
  physics: { density: 600 },
}

const { cos, max, PI, round, sin, sqrt } = Math

export default ({ height: h, reach, fronds, lean, detail, seed, color }) => {
  const r = dice(seed), body = linear(color), wood = clay(), m = clay(), pairs = round(30 * sqrt(detail)), thick = 0.035 * sqrt(h) + 0.02 * reach, bow = r.both(0.04)
  const core = (t) => [h * (lean * t ** 1.8 + bow * sin(t * PI)), -0.15 + (h + 0.15) * t, h * 0.05 * sin(t * 2.4 + seed)], rings = round(max(8, h * 7) * 3)
  wood.tube(Array.from({ length: rings + 1 }, (_, i) => core(i / rings)), (t) => thick * (1 + 0.55 * (1 - smooth(0, 0.12, t)) - 0.28 * t + 0.07 * (1 - ((t * rings) / 3) % 1)), max(9, round(13 * sqrt(detail))), (t, k) => scale(mix([0.24, 0.18, 0.12], [0.36, 0.3, 0.22], 0.5 + 0.5 * noise(t * h * 9, k * 1.3, seed)), 0.72 + 0.35 * (((t * rings) / 3) % 1)))
  const top = core(1)
  for (let i = 0; i < fronds; i++) {
    const k = (i + 0.5) / fronds, a = i * 2.39996 + r.both(0.15), long = reach * r.between(0.88, 1.08), rise = 1.25 * k - 0.12, phase = r.roll(), turn = r.both(0.2), tone = r.between(0.8, 1.15) * (1 + 0.2 * k), fall = 0.62 + 0.4 * (1 - k)
    const on = (t) => { const b = a + turn * t, q = long * (t - 0.1 * t * t) * cos(rise * 0.75 * (1 - 0.7 * t)); return [top[0] + cos(b) * q, top[1] - 0.02 + long * (rise * 0.85 * t - fall * t * t), top[2] + sin(b) * q] }
    wood.tube(Array.from({ length: 13 }, (_, j) => on(j / 12)), (t) => reach * (0.0125 - 0.0105 * t), 5, (t) => scale(mix([0.3, 0.3, 0.1], body, 0.3 + 0.4 * t), 1.15), (t) => [t ** 1.4, 0, phase])
    for (let j = 0; j <= pairs; j++) {
      const t = 0.14 + 0.86 * (j / pairs), at = on(t), way = unit(add(on(Math.min(1.002, t + 0.01)), on(t - 0.02), -1)), side = unit(cross(way, [0, 1, 0])), up = cross(side, way), len = long * 0.36 * (0.35 + 0.65 * sin(PI * Math.min(1, 0.12 + 0.86 * t) ** 1.1)) * r.between(0.9, 1.1), w = long * 0.0135
      for (const s of [1, -1]) {
        const out = unit(add(add(scale(side, s), way, 0.5 + 0.9 * t * t), up, 0.28 + r.both(0.08))), tint = scale(mix(body, [0.45, 0.5, 0.13], 0.25 * r.roll()), tone), ids = []
        for (const [x, y] of [[0, 0.5], [0.34, 1], [0.7, 0.72], [1, 0]]) { const c = add(add(at, out, len * x), [0, 1, 0], -0.55 * len * x * x); for (const e of y ? [-1, 1] : [0]) ids.push(m.put(add(c, way, e * w * y), scale(tint, x ? 1 : 0.7), [t ** 1.4, x, phase])) }
        m.tris.push(ids[0], ids[1], ids[3], ids[0], ids[3], ids[2], ids[2], ids[3], ids[5], ids[2], ids[5], ids[4], ids[4], ids[5], ids[6])
      }
    }
  }
  return send("palm", [["trunk", wood, "bark", { crease: 70, sway: true }], ["fronds", m, "leaf", { crease: 180, sway: true }]])
}
