import { add, clay, dice, linear, mix, params, scale, send, smooth } from "./mesh.js"

export const part = {
  name: "Sea urchin",
  provide: "reef.urchin",
  note: "A round shell full of spines. Origin on the ground",
  params: params(0.16, "#3c2346", { tip: { value: "#8a5a94", role: "tip" }, spines: { value: 120, min: 20, max: 500, step: 1 } }),
  physics: { density: 1300 },
}

const { cos, PI, round, sin, sqrt } = Math

export default ({ size, seed, detail, color, tip, spines }) => {
  const r = dice(seed), body = linear(color), pale = linear(tip), R = size * 0.24, shell = clay(), needles = clay(), mid = [0, R * 0.72, 0]
  shell.grid(round(14 * sqrt(detail)), round(30 * sqrt(detail)), (v, u, put) => { const e = PI * v, a = 2 * PI * u, k = R * (1 + 0.03 * cos(a * 10)); put([sin(e) * cos(a) * k, mid[1] + cos(e) * k * 0.76, sin(e) * sin(a) * k], scale(body, 0.8 + 0.5 * smooth(0.6, 1, cos(a * 10)))) }, true)
  const n = round(spines * Math.min(1, 0.35 + 0.65 * detail))
  for (let i = 0; i < n; i++) {
    const y = 1 - (1.55 * (i + 0.5)) / n, q = sqrt(Math.max(0, 1 - y * y)), a = i * 2.39996 + r.both(0.12), dir = [cos(a) * q + r.both(0.1), y + r.both(0.1), sin(a) * q + r.both(0.1)], from = add(mid, [cos(a) * q * R, y * R * 0.76, sin(a) * q * R], 0.95), long = size * r.between(0.24, 0.36) * (0.72 + 0.28 * Math.max(0, y + 0.5))
    const end = add(from, dir, long)
    if (end[1] < 0) end[1] = 0.002 * size
    needles.tube([from, mix(from, end, 0.5), end], (t) => size * 0.0085 * (1 - 0.86 * t), 4, (t) => mix(body, pale, t * 0.8))
  }
  return send("urchin", [["shell", shell, "satin"], ["spines", needles, "satin"]])
}
