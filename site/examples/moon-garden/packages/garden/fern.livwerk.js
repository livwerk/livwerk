import { add, clay, cross, dice, linear, mix, scale, send, unit } from "./mesh.js"

export const part = {
  name: "Fern",
  provide: "plant.tropical",
  note: "A rosette of arching fronds. Carries sway data. Origin on the soil",
  params: {
    size: { value: 0.9, min: 0.15, max: 3, unit: "m", note: "Width" },
    fronds: { value: 22, min: 5, max: 60, step: 1 },
    detail: { value: 1, min: 0.3, max: 3 },
    seed: { value: 1, min: 1, max: 999, step: 1 },
    color: { value: "#4f8a3a", role: "leaf" },
  },
  physics: { density: 500 },
}

const { cos, PI, round, sin, sqrt } = Math

export default ({ size, fronds, detail, seed, color }) => {
  const r = dice(seed), body = linear(color), m = clay(), stalks = clay(), pairs = round(24 * sqrt(detail))
  for (let i = 0; i < fronds; i++) {
    const k = (i + 0.5) / fronds, a = i * 2.39996 + r.both(0.2), long = size * 0.56 * r.between(0.85, 1.12) * (1 - 0.25 * k), rise = 0.45 + 0.95 * k, phase = r.roll(), turn = r.both(0.25), tone = r.between(0.78, 1.18) * (1 + 0.25 * k)
    const on = (t) => { const e = rise * (1 - 1.55 * t * (1 - 0.35 * k)), b = a + turn * t; return [cos(b) * long * (t - 0.12 * t * t) * cos(0.55 * e), 0.015 * size + long * (rise * t * 0.95 - (0.95 + 0.2 * (1 - k)) * t * t * 0.82), sin(b) * long * (t - 0.12 * t * t) * cos(0.55 * e)] }
    const pts = Array.from({ length: 11 }, (_, j) => on(j / 10)), move = (t) => [t ** 1.3, 0, phase]
    stalks.tube(pts, (t) => size * (0.0042 - 0.003 * t), 4, () => scale([0.17, 0.13, 0.05], 1), move)
    for (let j = 1; j <= pairs; j++) {
      const t = 0.1 + 0.9 * (j / pairs) ** 0.95, at = on(t), way = unit(add(on(Math.min(1.001, t + 0.01)), on(t - 0.02), -1)), side = unit(cross(way, [0, 1, 0])), up = cross(side, way), reach = long * 0.24 * sin(PI * Math.min(1, 0.1 + 0.9 * t) ** 1.15) ** 0.8 * (t > 0.985 ? 0.3 : 1) + 0.006 * size, w = (long / pairs) * 0.56
      for (const s of [1, -1]) {
        const out = unit(add(add(scale(side, s), way, 0.32 + 0.4 * t), up, -0.16)), q = (x, y) => add(add(at, out, reach * x), way, w * y), tint = scale(mix(body, [0.5, 0.56, 0.14], 0.35 * t), tone), sw = (x) => [t ** 1.3, x, phase]
        const ids = [[0, -0.5], [0, 0.5], [0.5, -0.62], [0.5, 0.6], [1, 0.3]].map(([x, y]) => m.put(add(q(x, y), up, -0.12 * reach * x * x), scale(tint, x ? 1 : 0.75), sw(x)))
        m.tris.push(ids[0], ids[1], ids[3], ids[0], ids[3], ids[2], ids[2], ids[3], ids[4])
      }
    }
  }
  return send("fern", [["fronds", m, "leaf", { crease: 180, sway: true }], ["stalks", stalks, "stalk", { crease: 180, sway: true }]])
}
