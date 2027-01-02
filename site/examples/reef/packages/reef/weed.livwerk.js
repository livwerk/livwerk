import { add, clay, dice, linear, mix, params, scale, send, smooth, unit, cross } from "./mesh.js"

export const part = {
  name: "Seaweed",
  provide: "reef.weed",
  note: "kelp: stems with ruffled blades and floats. grass: a tuft of eelgrass. Carries sway data. Origin on the ground",
  params: params(1.6, "#8a8a2f", { kind: { value: "kelp", note: "kelp or grass" }, many: { value: 3, min: 1, max: 60, step: 1, note: "Stems of kelp; grass grows eight leaves for each" } }),
  physics: { density: 1030 },
}

const { cos, max, PI, round, sin, sqrt } = Math

const kelp = (m, { size, body, d, r, many }) => {
  for (let s = 0; s < many; s++) {
    const a = s * 2.4 + r.both(0.4), phase = r.roll(), high = size * r.between(0.72, 1), steps = round(high / size * 13 * max(0.6, Math.min(1, sqrt(d)))), at = (t) => [cos(a) * size * 0.05 * s ** 0.5 + size * 0.07 * sin(t * 4 + a) * t, -0.05 * size * (1 - t) + high * t, sin(a) * size * 0.05 * s ** 0.5 + size * 0.06 * sin(t * 3.1 + a * 2) * t]
    const pts = Array.from({ length: steps + 1 }, (_, i) => at(i / steps)), move = (t) => [t ** 1.4, 0, phase]
    m.tube(pts, (t) => size * 0.006 * (1 - 0.5 * t), 5, () => scale(body, 0.55), move)
    for (let i = 1; i <= steps; i++) {
      const t = i / steps, turn = i * 2.2 + a, out = unit([cos(turn), 0.35 + 0.5 * t, sin(turn)]), long = size * r.between(0.27, 0.4) * (1 - 0.35 * t), wide = long * 0.12, side = unit(cross(out, [0, 1, 0])), from = pts[i], tone = r.between(0.85, 1.2), rows = max(3, round(6 * sqrt(d))), knob = size * 0.0105
      m.tube([from, add(from, out, knob), add(from, out, knob * 2.2), add(from, out, knob * 3.4)], (k) => knob * (0.3 + 0.75 * sin(PI * (0.1 + 0.8 * k))), 4, () => scale(body, 1.15), () => [t ** 1.4, 0.05, phase])
      m.grid(rows, d > 1.5 ? 4 : 2, (v, u, put) => {
        const x = u * 2 - 1, w = wide * sin(PI * (0.08 + 0.92 * v) ** 0.75) ** 0.8 * (v === 1 ? 0.05 : 1), ruffle = 0.16 * wide * sin(v * 22 + turn + x * 1.5) * Math.abs(x), p = add(add(add(from, out, knob * 2.8 + long * v), side, x * w), [0, 1, 0], ruffle - long * 0.42 * v * v)
        put(p, scale(mix(body, [0.42, 0.36, 0.07], 0.35 * v), tone * (x === 0 ? 0.78 : 1)), [t ** 1.4, v, (phase + i * 0.13) % 1])
      })
    }
  }
}

const grass = (m, { size, body, d, r, many }) => {
  for (let i = 0; i < many * 8; i++) {
    const a = i * 2.4, far = size * 0.028 * sqrt(i), high = size * r.between(0.55, 1), lean = r.between(0.12, 0.42), turn = a + r.both(1), w = size * 0.011 * r.between(0.8, 1.3), phase = r.roll(), tone = r.between(0.75, 1.25), curl = r.both(0.5)
    m.grid(max(4, round(8 * sqrt(d))), 1, (v, u, put) => { const k = high * lean * v * v, b = turn + curl * v, x = (u * 2 - 1) * w * (1 - v ** 4 * 0.9); put([cos(a) * far + cos(turn) * k - sin(b) * x, -0.03 * size + high * v * (1 - 0.18 * lean * v), sin(a) * far + sin(turn) * k + cos(b) * x], scale(mix(scale(body, 0.5), body, smooth(0, 0.5, v)), tone), [v ** 1.5, 0.4 * v, phase]) })
  }
}

export default ({ size, seed, detail, color, kind, many }) => {
  const make = { kelp, grass }[kind], m = clay()
  if (!make) throw new Error("kind expects kelp or grass, got " + kind)
  make(m, { size, d: detail, body: linear(color), r: dice(seed), many })
  return send("weed", [[kind, m, "thin", { crease: 180, sway: true }]])
}
