import { box, cyl, group, lathe, limb, mm, sind, cosd } from "livwerk"
import { flat } from "./flat.js"
import { stone } from "./skins.js"

export const part = {
  name: "Stone lantern",
  provide: "garden.lantern",
  note: "Six sided. On a shaft, or low on four curved legs beside water",
  params: {
    height: { value: 1.5, min: 0.5, max: 3, unit: "m" },
    low: { value: false, note: "Stands on four legs with a wide roof" },
    power: { value: 9, min: 0, max: 40, note: "Light of the flame, 0 is off" },
    moss: { value: 0.5, min: 0, max: 1 },
    color: { value: "#8b8a83", role: "stone" },
  },
  goals: { light: { by: "height", note: "Height of the flame above the ground" } },
  physics: { density: 2600, friction: 0.7 },
}

const ring = (r, turn = 0) => Array.from({ length: 6 }, (_, i) => [-r * sind(60 * i + 30 + turn), r * cosd(60 * i + 30 + turn)])

export default ({ height, low, power, moss, color }) => {
  const skin = stone(color, moss), u = height / (low ? 0.92 : 1.5)
  const slab = (name, r, y, h, round = 0.014) => flat(name, ring(r * u), (y + h) * u, { depth: h * u, round: round * u })
  const turned = (name, y, profile, segs) => lathe(name, { profile: profile.map(([a, b]) => [a * u, b * u]), ...(segs && { segs }) }).at([0, y * u, 0], { float: true, by: "origin", ...(segs && { spin: 30 }) })
  const foot = low
    ? [0, 1, 2, 3].map((i) => { const a = 45 + 90 * i, at = (r, y) => [sind(a) * r * u, y * u, cosd(a) * r * u]; return limb("leg", { key: i + 1, path: [at(0.285, 0), at(0.3, 0.1), at(0.25, 0.22), at(0.13, 0.31)], radius: [0.05, 0.046, 0.055, 0.075].map((r) => r * u) }) })
    : [slab("base", 0.3, 0, 0.12, 0.03), turned("lotus", 0.11, [[0, 0], [0.25, 0], [0.245, 0.03], [0.19, 0.07], [0.13, 0.085], [0, 0.085]]), turned("shaft", 0.18, [[0, 0], [0.112, 0], [0.1, 0.05], [0.098, 0.27], [0.116, 0.28], [0.116, 0.33], [0.098, 0.34], [0.1, 0.57], [0.112, 0.62], [0, 0.62]])]
  const y0 = low ? 0.29 : 0.79, room = low ? 0.17 : 0.215
  const platform = [turned("bowl", y0, [[0, 0], [0.12, 0], [0.19, 0.035], [0.235, 0.075], [0, 0.075]]), slab("platform", 0.27, y0 + 0.07, 0.055)]
  const y1 = y0 + 0.122, wide = 0.175, tall = room
  const chamber = flat("chamber", ring(wide * u), (y1 + tall) * u, { depth: tall * u, round: 0.008 * u })
  const inner = cyl("hollow", { radius: 0.118 * u, height: (tall - 0.035) * u }).at([0, (y1 + 0.02) * u, 0], { float: true })
  const gates = [0, 60, 120].map((a) => box("window", { size: [0.105 * u, (tall - 0.085) * u, 1 * u], round: 0 }).center([0, (y1 + tall * 0.5) * u, 0], { spin: a }))
  chamber.subtract(inner, ...gates)
  const y2 = y1 + tall - 0.006, out = low ? 0.43 : 0.34, rise = low ? 0.15 : 0.185
  const roof = turned("roof", y2, [[0, 0.01], [0.15, 0], [out * 0.97, -0.012], [out, 0.006], [out * 0.98, 0.045], [out * 0.7, 0.066], [out * 0.42, 0.105], [0.09, rise], [0, rise]], 6)
  const tips = low ? [] : Array.from({ length: 6 }, (_, i) => { const a = 60 * i + 30, at = (r, y) => [sind(a) * r * u, (y2 + y) * u, cosd(a) * r * u]; return limb("curl", { key: i + 1, path: [at(out * 0.8, 0.045), at(out * 0.96, 0.04), at(out * 1.05, 0.066), at(out * 1.03, 0.1)], radius: [0.022, 0.027, 0.022, 0.011].map((r) => r * u) }) })
  const jewel = turned("jewel", y2 + rise - 0.005, [[0, 0], [0.075, 0], [0.088, 0.016], [0.06, 0.03], [0.045, 0.036], [0.066, 0.062], [0.068, 0.088], [0.045, 0.122], [0.012, 0.15], [0, 0.156]])
  const flame = [
    cyl("candle", { radius: 0.022 * u, height: 0.05 * u, round: mm(2), mat: { color: "#eee2c6", rough: 0.6, soft: 0.8 } }).at([0, (y1 + 0.02) * u, 0], { float: true }),
    lathe("flame", { profile: [[0, 0], [0.011, 0.012], [0.013, 0.024], [0.007, 0.045], [0, 0.064]].map(([a, b]) => [a * u, b * u]), mat: { color: "#ffd59a", rough: 0.6, ...(power && { glow: { color: "#ffa64d", power } }) } }).at([0, (y1 + 0.068) * u, 0], { float: true, by: "origin" }),
  ]
  const body = group("stone", [...foot, ...platform, chamber, roof, ...tips, jewel], { mat: skin })
  return group("lantern", [body, ...flame]).measure("light", (y1 + 0.1) * u)
}
