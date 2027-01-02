import { ball, cyl, group, lathe, look, mm, rod } from "livwerk"
import { brass } from "./skins.js"

export const part = {
  name: "Enamel pendant lamp",
  provide: "lighting.pendant",
  note: "Hangs from the origin",
  error: 0.3,
  params: {
    drop: { value: 0.8, min: 0.15, max: 3, unit: "m", note: "From the ceiling to the rim of the shade" },
    radius: { value: 0.19, min: 0.1, max: 0.4, unit: "m" },
    power: { value: 14, min: 0, max: 60, note: "Light of the bulb, 0 is off" },
    color: { value: "#2f4f4a", role: "enamel" },
  },
  physics: { mass: 1.4 },
}

export default ({ drop, radius: r, power, color }) => {
  const enamel = look({ color, rough: 0.16, coat: 0.6 }), white = { name: "white enamel", color: "#f4f0e6", rough: 0.25, coat: 0.5 }, h = r * 0.72, rim = -drop, w = mm(2)
  const shade = (name, out, mat) => lathe(name, { segs: 40, profile: [[mm(26), h], [mm(34), h * 0.86], [r * 0.42, h * 0.66], [r * 0.82, h * 0.27], [r, mm(3)], [r, 0]].map(([x, y]) => [x - (out ? 0 : w), y]).concat([[r, 0], [r * 0.82, h * 0.27], [r * 0.42, h * 0.66], [mm(34), h * 0.86], [mm(26), h]].map(([x, y]) => [x - (out ? w : w * 2), y])).concat([[mm(26) - (out ? 0 : w), h]]), mat }).at([0, rim, 0], { float: true, by: "origin" })
  const neck = rim + h
  return group("pendant", [
    cyl("canopy", { radius: mm(48), top: mm(40), height: mm(26), round: mm(5), mat: enamel }).center([0, -mm(13), 0]),
    rod("cord", { radius: mm(3), height: drop - h - mm(60), mat: { color: "#211d1a", rough: 0.8 } }).at([0, neck + mm(44), 0], { float: true }),
    lathe("holder", { profile: [[0, 0], [mm(27), 0], [mm(28), mm(14)], [mm(20), mm(30)], [mm(9), mm(40)], [mm(8), mm(50)], [0, mm(50)]], mat: brass }).at([0, neck - mm(2), 0], { float: true, by: "origin" }),
    shade("shade", true, enamel), shade("lining", false, white),
    cyl("socket", { radius: mm(15), height: mm(40), mat: brass }).center([0, neck - mm(18), 0]),
    ball("bulb", { radius: mm(30), mat: { color: "#fff2d8", rough: 0.4, ...(power && { glow: { color: "#ffcf8e", power } }) } }).center([0, neck - mm(62), 0]),
  ])
}
