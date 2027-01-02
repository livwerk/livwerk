import { clay, dice, linear, mix, noise, params, scale, send, smooth } from "./mesh.js"

export const part = {
  name: "Starfish",
  provide: "reef.starfish",
  note: "Lies on the ground, origin below its middle",
  params: params(0.2, "#c8502a", { arms: { value: 5, min: 4, max: 12, step: 1 }, curl: { value: 0.35, min: 0, max: 1, note: "How much the arms bend" }, dots: { value: "#f2c98d", role: "dots" } }),
  physics: { density: 1100, friction: 0.9 },
}

const { abs, cos, PI, round, sin, sqrt } = Math

export default ({ size, seed, detail, color, arms, curl, dots }) => {
  const r = dice(seed), body = linear(color), pale = linear(dots), R = size / 2, m = clay(), cols = round(arms * 2 * Math.max(2, 5 * sqrt(detail))), rows = round(8 * sqrt(detail)), bends = Array.from({ length: arms }, () => [r.both(curl), r.between(0.9, 1.08), r.both(curl)])
  const reach = (x) => 0.36 + 0.64 * (1 - abs(x)) ** 1.5
  for (const up of [1, -1]) m.grid(up > 0 ? rows : 2, cols, (v, u, put) => {
    const q = u * arms, arm = round(q) % arms, x = (q - round(q)) * 2, [bend, long, rise] = bends[arm], k = R * v * reach(x) * (1 + (long - 1) * (1 - abs(x))), a = up * ((2 * PI * q) / arms + bend * (v * (1 - abs(x))) ** 2 * 0.8)
    const mid = 1 - abs(x), ridge = (1 - v ** 2.2) ** 0.5, h = R * (0.3 - 0.13 * v) * ridge * (0.55 + 0.45 * mid), wave = R * 0.1 * rise * smooth(0.45, 1, v) * mid
    const dot = smooth(0.35, 0.7, noise((cos(a) * k * 34) / size, seed, (sin(a) * k * 58) / size)), line = smooth(0.12, 0, abs(x) * (0.3 + v)) * smooth(0.05, 0.2, v) * (0.5 + 0.5 * sin(v * 60))
    put([cos(a) * k, up > 0 ? h + wave + R * 0.02 * (dot + line) : wave - R * 0.012 * (1 - v), sin(a) * k], up > 0 ? mix(scale(body, 0.8 + 0.3 * mid), pale, Math.max(dot * 0.75, line * 0.85)) : scale(pale, 0.75))
  }, true)
  return send("starfish", [["body", m, "matte", { crease: 180 }]])
}
