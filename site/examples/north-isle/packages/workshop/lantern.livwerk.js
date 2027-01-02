import { ball, box, cyl, group, lathe, limb, mm } from "livwerk"
import { brass, glass, iron } from "./skins.js"

export const part = {
  name: "Wall lantern",
  provide: "lighting.lantern",
  note: "Hangs on an iron arm. The wall plate is at the origin, facing forward",
  params: {
    reach: { value: 0.24, min: 0.14, max: 0.5, unit: "m" },
    size: { value: 0.16, min: 0.1, max: 0.3, unit: "m", note: "Width of the lantern" },
    power: { value: 10, min: 0, max: 60, note: "Light of the flame, 0 is off" },
  },
  physics: { mass: 2.2 },
}

export default ({ reach, size: s, power }) => {
  const h = s * 1.35, top = mm(20), z = reach, low = top - s * 0.36 - mm(4) - h, post = mm(9), a = s / 2 - post / 2
  const at = (x, y, d) => [x, y, z + d]
  return group("lantern", [
    box("plate", { size: [mm(46), mm(170), mm(8)], round: mm(3), mat: iron }).center([0, 0, mm(4)]),
    ...[1, -1].map((k) => cyl("bolt", { radius: mm(8), height: mm(8), round: mm(3), mat: iron }).lay("front").center([0, k * mm(64), mm(10)])),
    limb("arm", { path: [[0, -mm(56), mm(6)], [0, mm(20), reach * 0.3], [0, mm(58), reach * 0.72], [0, mm(46), reach], [0, top, reach]], radius: mm([8, 8, 7.5, 6.5, 5]), mat: iron }),
    lathe("roof", { profile: [[0, 0], [s * 0.66, 0], [s * 0.68, mm(6)], [s * 0.3, s * 0.24], [s * 0.12, s * 0.3], [mm(8), s * 0.36], [0, s * 0.36]], segs: 4, mat: iron }).at([0, low + h - mm(2), z], { float: true, by: "origin", spin: 45 }),
    box("base", { size: [s * 1.1, mm(12), s * 1.1], round: mm(3), mat: iron }).center(at(0, low + mm(6), 0)),
    ...[1, -1].flatMap((i) => [1, -1].map((k) => box("post", { size: [post, h - mm(10), post], round: mm(1.5), mat: iron }).center(at(i * a, low + h / 2 + mm(5), k * a)))),
    ...[1, -1].map((k) => box("pane", { size: [s - post * 2, h - mm(16), mm(3)], round: 0, mat: glass }).center(at(0, low + h / 2 + mm(2), k * a))),
    ...[1, -1].map((k) => box("side pane", { size: [mm(3), h - mm(16), s - post * 2], round: 0, mat: glass }).center(at(k * a, low + h / 2 + mm(2), 0))),
    cyl("candle", { radius: s * 0.13, height: h * 0.36, round: mm(3), mat: { color: "#f0e5cb", rough: 0.55, soft: 0.8 } }).center(at(0, low + mm(11) + h * 0.18, 0)),
    ball("flame", { radius: [s * 0.055, s * 0.13, s * 0.055], mat: { color: "#ffd9a0", rough: 0.6, ...(power && { glow: { color: "#ffae57", power } }) } }).center(at(0, low + mm(9) + h * 0.36 + s * 0.13, 0)),
    cyl("ring", { radius: mm(7), height: mm(10), round: mm(2), mat: brass }).center(at(0, low + h + s * 0.36, 0)),
  ])
}
