import { clay, linear, mix, noise, params, scale, send, smooth } from "./mesh.js"

export const part = {
  name: "Shell",
  provide: "reef.shell",
  note: "scallop: a ribbed fan. whelk: a spiral with an open mouth. Lies on the ground",
  params: params(0.09, "#d98f6e", { kind: { value: "scallop", note: "scallop or whelk" }, pale: { value: "#f6e8d6", role: "pale" } }),
  physics: { density: 2000, friction: 0.5 },
}

const { cos, exp, PI, round, sin, sqrt } = Math

const scallop = (m, { size, body, pale, d, seed }) => {
  const ribs = 11, cols = ribs * Math.max(2, round(4 * sqrt(d))), rows = round(8 * sqrt(d))
  for (const up of [1, -1]) m.grid(up > 0 ? rows : 2, cols, (v, u, put) => {
    const q = up > 0 ? u : 1 - u, a = (q - 0.5) * 2.45, rib = 0.5 + 0.5 * cos(2 * PI * ribs * q), edge = 1 - 0.1 * Math.abs(a / 1.225) ** 3 + 0.018 * rib, k = size * 0.94 * v * edge, x = sin(a) * k * 1.04, z = cos(a) * k - size * 0.44, dome = size * 0.27 * sin(PI * Math.min(1, 0.06 + 0.9 * v ** 0.75)) ** 0.9 * (1 - (a / 1.45) ** 2) ** 0.6
    const band = 0.5 + 0.5 * sin(v * 26 + 1.5 * noise(a * 3, v * 5, seed)), tone = mix(mix(body, pale, 0.25 + 0.5 * band), pale, 0.55 * (1 - v)), lift = up > 0 ? 0 : -size * 0.016 * (1 - v ** 6)
    put([x, dome + size * 0.014 * rib * smooth(0.05, 0.4, v) + lift, z], up > 0 ? scale(tone, 0.72 + 0.32 * rib) : mix(pale, body, 0.12))
  }, false, true)
  for (const s of [1, -1]) m.grid(3, 3, (v, u, put) => put([s * size * (0.02 + 0.24 * u), size * (0.035 + 0.008 * sin(v * 9)) * (1 - 0.5 * u) + (v > 0.9 ? 0.004 * size : 0), -size * 0.455 + size * 0.15 * v * (1 - 0.35 * u)], mix(body, pale, 0.6)))
}

const whelk = (m, { size, body, pale, d, seed }) => {
  const turns = 5.2, rows = round(76 * sqrt(d)), cols = round(9 * sqrt(d)), grow = 0.34, R = size * 0.19
  m.grid(rows, cols, (v, u, put) => {
    const t = v * turns * 2 * PI, k = exp(grow * (t / (2 * PI) - turns) * 1.55), a = 2 * PI * u, flare = smooth(0.93, 1, v), tube = R * k * (1 + 0.25 * flare), ring = R * k * 0.74, knob = 1 + 0.12 * smooth(0.5, 1, sin(t * 4.5)) * smooth(0.6, 1, cos(a - 0.9)) + 0.018 * sin(a * 16)
    const q = ring + cos(a) * tube * 0.74 * knob, y = -size * 0.74 * k + sin(a) * tube * 1.02 * knob * (sin(a) < 0 ? 1 + 0.9 * smooth(0.72, 1, v) : 1)
    const band = smooth(0.1, 0.6, noise(t * 1.7, a * 1.3, seed) + 0.5 * sin(a * 5)), p = [cos(t) * q, y, sin(t) * q]
    put([p[0], p[2] + R * 1.3, p[1] + size * 0.5], flare > 0.6 ? mix(pale, body, 0.3) : mix(mix(pale, body, 0.35 + 0.65 * band), scale(body, 0.6), 0.3 * band))
  }, true, true)
  m.grid(3, cols, (v, u, put) => { const t = turns * 2 * PI, a = -2 * PI * u, tube = R * 1.25 * (0.98 - 0.3 * v), q = R * 0.74 + cos(a) * tube * 0.74, y = -size * 0.74 + sin(a) * tube * 1.02 * (sin(a) < 0 ? 1.9 : 1), back = t - v * 0.75; put([cos(back) * q, sin(back) * q + R * 1.3, y + size * 0.5], mix(body, pale, 0.35 * (1 - v))) }, true)
}

export default ({ size, seed, detail, color, pale, kind }) => {
  const make = { scallop, whelk }[kind], m = clay()
  if (!make) throw new Error("kind expects scallop or whelk, got " + kind)
  make(m, { size, seed, d: detail, body: linear(color), pale: linear(pale) })
  return send("shell", [[kind, m, "satin", { crease: 80 }]])
}
