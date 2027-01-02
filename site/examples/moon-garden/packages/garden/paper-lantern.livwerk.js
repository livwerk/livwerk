import { ball, group, lathe, look, mm, rod, torus } from "livwerk"

export const part = {
  name: "Paper lantern",
  provide: "garden.paper-lantern",
  note: "Ribbed paper on bamboo rings. Hangs from the origin",
  params: {
    radius: { value: 0.16, min: 0.08, max: 0.5, unit: "m" },
    height: { value: 0.36, min: 0.15, max: 1, unit: "m" },
    drop: { value: 0.25, min: 0.02, max: 2, unit: "m", note: "Length of the cord" },
    ribs: { value: 13, min: 5, max: 30, step: 1 },
    power: { value: 1.6, min: 0, max: 8, note: "Glow of the paper, 0 is off" },
    color: { value: "#f3c98b", role: "paper" },
  },
  physics: { mass: 0.15 },
}

export default ({ radius: r, height: h, drop, ribs, power, color }) => {
  const n = ribs * 6, top = -drop, belly = (t) => r * (0.52 + 0.48 * Math.sin(Math.PI * (0.08 + 0.84 * t)) ** 0.7), at = (t) => belly(t) - r * 0.026 * (0.5 - 0.5 * Math.cos(2 * Math.PI * t * ribs))
  const line = Array.from({ length: n + 1 }, (_, i) => [at(i / n), h * (i / n)]), skin = [...line, ...[...line].reverse().map(([x, y]) => [x - mm(1), y])]
  const paper = look({ name: "paper " + color, color, rough: 0.85, soft: 0.6, ...(power && { glow: { color, power } }) }), wood = { name: "lantern ring", color: "#2b211b", rough: 0.5, coat: 0.3 }
  const hoop = (y, name) => lathe(name, { profile: [[belly(0) - mm(7), 0], [belly(0) + mm(3), 0], [belly(0) + mm(3), mm(16)], [belly(0) - mm(7), mm(16)], [belly(0) - mm(7), 0]], mat: wood }).at([0, y, 0], { float: true, by: "origin" })
  return group("paper lantern", [
    lathe("paper", { profile: [...skin, skin[0]], curve: false, mat: paper }).at([0, top - h, 0], { float: true, by: "origin" }), hoop(top - mm(8), "upper ring"), hoop(top - h - mm(8), "lower ring"),
    rod("crossbar", { radius: mm(3), height: belly(0) * 2, mat: wood }).lay("left").center([0, top + mm(4), 0]), rod("cord", { radius: mm(1.8), height: drop, mat: wood }).at([0, top, 0], { float: true }),
    ball("bulb", { radius: r * 0.18, mat: { color: "#fff0d0", rough: 0.5, ...(power && { glow: { color: "#ffc27a", power: power * 5 } }) } }).center([0, top - h * 0.55, 0], { float: true }), torus("knot", { radius: mm(6), tube: mm(1.6), mat: wood }).lay("front").center([0, -mm(5), 0]),
  ])
}
