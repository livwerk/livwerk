import { box, cyl, group, lathe, mm, tube } from "livwerk"
import { lacquer, timber } from "./skins.js"

export const part = {
  name: "Arched bridge",
  provide: "garden.bridge",
  note: "Spans along x. Both ends stand on the ground at the height of the origin",
  params: {
    span: { value: 3.2, min: 1.4, max: 10, unit: "m" },
    width: { value: 1.1, min: 0.6, max: 2.4, unit: "m" },
    rise: { value: 0.5, min: 0.1, max: 2, unit: "m", note: "Height of the middle above the ends" },
    rail: { value: 0.62, min: 0, max: 1.1, unit: "m", note: "Height of the handrail, 0 for none" },
    color: { value: "#a8321f", role: "lacquer" },
  },
  goals: { clear: { by: "rise", note: "Clear height under the middle" } },
  physics: { density: 700 },
}

export default ({ span, width, rise, rail, color }) => {
  const red = lacquer(color), deck = timber(), y = (x) => rise * (1 - (2 * x / span) ** 2) + mm(90), lean = (x) => (Math.atan((-8 * rise * x) / span ** 2) * 180) / Math.PI
  const arc = (z, lift, grow = 0) => Array.from({ length: 17 }, (_, i) => { const x = (i / 16 - 0.5) * (span + grow); return [x, y(x) + lift, z] })
  const beams = [1, -1].map((s) => tube("beam", { path: arc((s * (width - mm(110))) / 2, -mm(75)), up: [0, 0, 1], curve: true, section: [[-mm(70), -mm(35)], [mm(70), -mm(35)], [mm(70), mm(35)], [-mm(70), mm(35)]], mat: red }))
  let long = 0
  const steps = Array.from({ length: 200 }, (_, i) => { const a = (i / 200 - 0.5) * span, b = ((i + 1) / 200 - 0.5) * span; long += Math.hypot(b - a, y(b) - y(a)); return [b, long] })
  const count = Math.round(long / mm(128)), planks = Array.from({ length: count }, (_, i) => { const want = ((i + 0.5) / count) * long, x = steps.find((s) => s[1] >= want)[0]; return box("plank", { key: i + 1, size: [long / count - mm(7), mm(32), width], round: mm(4), mat: deck }).center([x, y(x) + mm(10), 0], { lean: { left: -lean(x) } }) })
  const posts = Math.max(3, Math.round(span / 0.85) | 1), sides = rail ? [1, -1].flatMap((s) => {
    const z = s * (width / 2 - mm(45)), marks = Array.from({ length: posts }, (_, i) => (i / (posts - 1) - 0.5) * (span - mm(180)))
    return [
      ...marks.map((x, i) => { const end = i === 0 || i === posts - 1; return [cyl("post", { key: i + 1 + (s < 0 ? posts : 0), radius: mm(end ? 48 : 34), height: rail + (end ? mm(110) : mm(20)), round: mm(4), mat: red }).at([x, y(x), z], { float: true }), ...(end ? [lathe("cap", { profile: [[0, 0], [mm(52), 0], [mm(54), mm(14)], [mm(38), mm(22)], [mm(50), mm(48)], [mm(44), mm(76)], [mm(12), mm(112)], [0, mm(116)]], mat: { name: "dark bronze", color: "#3a3428", metal: 0.9, rough: 0.45 } }).at([x, y(x) + rail + mm(106), z], { float: true, by: "origin" })] : [])] }).flat(),
      ...[[rail, 27], [rail * 0.52, 19]].map(([up, r], k) => tube("handrail", { key: k + 1 + (s < 0 ? 2 : 0), path: arc(z, up, -mm(180)), radius: mm(r), curve: true, mat: red })),
    ]
  }) : []
  return group("bridge", [...beams, ...planks, ...sides]).measure("clear", y(0) - mm(145))
}
