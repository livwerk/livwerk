import { clay, dice, linear, mix, params, scale, send, smooth } from "./mesh.js"

export const part = {
  name: "Sea anemone",
  provide: "reef.anemone",
  note: "A short column crowned with tentacles. Carries sway data. Origin on the ground",
  params: params(0.24, "#d9a06f", { tip: { value: "#c463a8", role: "tip" }, open: { value: 1, min: 0.1, max: 1, note: "0.1 is drawn in" }, tentacles: { value: 84, min: 16, max: 320, step: 1 }, glow: { value: 0, min: 0, max: 20, note: "Shines in the color of the tips, for the deep sea" } }),
  physics: { density: 1050 },
}

const { cos, max, PI, round, sin, sqrt } = Math

export default ({ size, seed, detail, color, tip, open, tentacles, glow }) => {
  const r = dice(seed), body = linear(color), pale = linear(tip), base = clay(), arms = clay(), R = size * 0.2, h = size * 0.24
  const side = [[R * 1.25, -0.04 * size], [R * 1.12, 0.03 * size], [R * 0.86, h * 0.45], [R * 0.95, h * 0.8], [R * 1.18, h * 0.97], [R * 1.1, h * 1.03], [R * 0.6, h * 0.95], [R * 0.16, h * 0.86], [0.001, h * 0.84]]
  base.grid(side.length - 1, round(28 * sqrt(detail)), (v, u, put) => { const [q, y] = side[round(v * (side.length - 1))], a = 2 * PI * u, k = q * (1 + 0.05 * sin(a * 14)); put([cos(a) * k, y, sin(a) * k], v > 0.95 ? scale(pale, 0.7) : mix(scale(body, 0.55), body, v)) }, true, true)
  const n = round(tentacles * Math.min(1, 0.4 + 0.6 * detail)), steps = max(3, round(5 * sqrt(detail)))
  for (let i = 0; i < n; i++) {
    const k = sqrt((i + 0.6) / n), a = i * 2.39996 + r.both(0.2), from = R * (0.35 + 0.72 * k), long = size * r.between(0.36, 0.52) * (0.55 + 0.45 * open), out = (0.12 + 1.15 * k) * open - 0.25 * (1 - open), phase = r.roll(), bend = r.both(0.5)
    const pts = Array.from({ length: steps + 1 }, (_, j) => { const t = j / steps, e = out * (0.55 + 0.75 * t), q = from + long * t * sin(e), b = a + bend * t * t; return [cos(b) * q, h * 0.93 + long * t * cos(e) * (1 - 0.12 * t), sin(b) * q] })
    const w = size * 0.0145 * r.between(0.85, 1.2)
    arms.tube(pts, (t) => w * (1 - 0.5 * t + 0.62 * smooth(0.82, 0.95, t)), max(4, round(4.4 * sqrt(detail))), (t) => mix(scale(body, 0.7 + 0.5 * t), pale, smooth(0.72, 0.92, t)), (t) => [t ** 1.4, t, phase])
  }
  return send("anemone", [["column", base, "satin"], ["tentacles", arms, "satin", { crease: 180, sway: true, glow, tint: tip }]])
}
