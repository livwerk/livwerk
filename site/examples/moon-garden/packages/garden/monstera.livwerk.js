import { add, clay, cross, dice, linear, mix, scale, send, smooth, unit } from "./mesh.js"

export const part = {
  name: "Monstera",
  provide: "plant.tropical",
  note: "Split leaves on long stalks, for greenhouses and rooms. Carries sway data. Origin on the soil",
  params: {
    size: { value: 1.1, min: 0.3, max: 3, unit: "m", note: "Height" },
    leaves: { value: 13, min: 3, max: 40, step: 1 },
    splits: { value: 6, min: 0, max: 9, step: 1, note: "Cuts on each side of a leaf" },
    detail: { value: 1, min: 0.3, max: 3 },
    seed: { value: 1, min: 1, max: 999, step: 1 },
    color: { value: "#2f6b35", role: "leaf" },
  },
  physics: { density: 600 },
}

const { abs, cos, max, PI, round, sin, sqrt } = Math

const blade = (m, { at, way, side, up, long, tone, body, splits, d, phase, droop }) => {
  const lobes = splits + 2, across = max(3, round(5 * sqrt(d))), cols = max(2, round(3 * sqrt(d)))
  const width = (t) => long * 0.52 * sin(PI * Math.min(1, 0.16 + 0.84 * t) ** 0.95) ** 0.75
  for (const s of [1, -1]) for (let i = 0; i < lobes; i++) {
    m.grid(across, cols, (v, u, put) => {
      const mid = (i + 0.5) / lobes, gap = i === 0 || i === lobes - 1 ? 0.12 : 0.34, narrow = 1 - gap * smooth(0.34, 1, v) ** 0.8, t = mid + ((u - 0.5) / lobes) * narrow, tipped = 1 - 0.14 * smooth(0.6, 1, v) * abs(u - 0.5) * 2, w = width(t) * v * tipped
      const along = long * (t - 0.14 * v * (1 - t) ** 2 * 2.6 + 0.16 * v * t), y = -droop * long * (along / long) ** 2 + 0.1 * long * v * (1 - v) + 0.07 * long * (v - 0.5 * v * v) - 0.11 * long * v * v
      const vein = v < 0.03 ? 1 : 0.45 * smooth(0.16, 0, abs(u - 0.5)) * (1 - v), p = add(add(add(at, way, along), side, s * w), up, y)
      put(p, scale(mix(body, [0.42, 0.55, 0.2], 0.5 * vein), tone * (0.88 + 0.2 * v)), [1, v, phase])
    }, false, s < 0)
  }
}

export default ({ size, leaves, splits, detail, seed, color }) => {
  const r = dice(seed), body = linear(color), green = clay(), stalks = clay()
  for (let i = 0; i < leaves; i++) {
    const k = (i + 0.5) / leaves, a = i * 2.39996 + r.both(0.25), old = 1 - k, high = size * (0.42 + 0.5 * k) * r.between(0.9, 1.06), far = size * (0.5 - 0.3 * k) * r.between(0.85, 1.15), dir = [cos(a), 0, sin(a)], phase = r.roll()
    const pts = Array.from({ length: 9 }, (_, j) => { const t = j / 8; return [dir[0] * far * t ** 1.5, -0.03 * size + high * (1 - (1 - t) ** 1.7) + 0.03 * size * t, dir[2] * far * t ** 1.5] }), at = pts.at(-1)
    stalks.tube(pts, (t) => size * (0.0125 - 0.005 * t), max(5, round(7 * sqrt(detail))), (t) => scale(body, 1.25 - 0.3 * t), (t) => [t ** 1.5, 0, phase])
    const way = unit([dir[0], -0.35 - 0.55 * old + r.both(0.12), dir[2]]), side = unit(cross(way, [0, 1, 0])), up = cross(side, way)
    blade(green, { at: add(at, way, -0.03 * size), way, side: unit(add(side, up, r.both(0.2))), up, long: size * r.between(0.3, 0.4) * (0.78 + 0.3 * old), tone: r.between(0.8, 1.15) * (1 + 0.45 * smooth(0.85, 1, k)), body, splits: k > 0.93 ? Math.min(2, splits) : splits, d: detail, phase, droop: 0.16 + 0.2 * old })
  }
  return send("monstera", [["leaves", green, "leaf", { crease: 180, sway: true }], ["stalks", stalks, "stalk", { crease: 180, sway: true }]])
}
