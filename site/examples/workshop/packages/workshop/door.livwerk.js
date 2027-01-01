import { box, cyl, group, limb, mm } from "livwerk"
import { brass, glass, iron, paint, timber } from "./skins.js"

export const part = {
  name: "Boarded door",
  provide: "opening.door",
  note: "Boards on three ledges, strap hinges, a light at eye level. Origin at the bottom center of the frame, the outside faces forward",
  params: {
    width: { value: 1, min: 0.7, max: 1.6, unit: "m" },
    height: { value: 2.05, min: 1.7, max: 2.8, unit: "m" },
    depth: { value: 0.11, min: 0.08, max: 0.35, unit: "m", note: "Depth of the frame" },
    boards: { value: 6, min: 3, max: 10, step: 1 },
    light: { value: true, note: "A small window in the door" },
    color: { value: "#2f5d57", role: "paint" },
    frame: { value: "oak", note: "Timber of the frame" },
  },
  goals: { clear: { by: "width", note: "Clear width of the doorway" } },
  physics: { density: 650 },
}

export default ({ width, height, depth, boards, light, color, frame }) => {
  const t = mm(62), oak = timber(frame), skin = paint(color, 0.55)
  const jambs = [1, -1].map((s) => box("jamb", { size: [t, height, depth], round: mm(4), mat: oak }).center([(s * (width - t)) / 2, height / 2, 0]))
  const head = box("head", { size: [width - 2 * t, t, depth], round: mm(4), mat: oak }).center([0, height - t / 2, 0])
  const sill = box("threshold", { size: [width - 2 * t, mm(22), depth], round: mm(4), mat: oak }).at([0, 0, 0])
  const gap = mm(3), w = width - 2 * t - gap * 2, low = mm(28), h = height - t - gap - low, z = depth / 2 - mm(20), each = w / boards, mid = low + h / 2
  const view = light && { w: w * 0.4, h: h * 0.2, y: low + h * 0.74 }
  const cut = view && box("opening", { size: [view.w, view.h, 0.2], round: 0 }).center([0, view.y, z])
  const planks = Array.from({ length: boards }, (_, i) => {
    const x = (i + 0.5 - boards / 2) * each, plank = box("board", { key: i + 1, size: [each - mm(1.2), h, mm(26)], round: mm(3.5), mat: skin }).center([x, mid, z])
    return view && Math.abs(x) - each / 2 < view.w / 2 ? plank.subtract(cut.clone()) : plank
  })
  const ledges = [0.1, 0.5, 0.9].map((k) => box("ledge", { size: [w - mm(30), mm(110), mm(24)], round: mm(4), mat: skin }).center([0, low + h * k, z - mm(25)]))
  const pane = view ? [
    box("glass", { size: [view.w, view.h, mm(4)], round: 0, mat: glass }).center([0, view.y, z]),
    ...[1, -1].map((s) => box("bead", { size: [mm(22), view.h + mm(40), mm(16)], round: mm(4), mat: skin }).center([(s * (view.w + mm(18))) / 2, view.y, z + mm(18)])),
    ...[1, -1].map((s) => box("bead rail", { size: [view.w - mm(4), mm(22), mm(16)], round: mm(4), mat: skin }).center([0, view.y + (s * (view.h + mm(18))) / 2, z + mm(18)])),
    box("bar", { size: [mm(16), view.h, mm(18)], round: mm(4), mat: skin }).center([0, view.y, z + mm(2)]), box("bar rail", { size: [view.w, mm(16), mm(18)], round: mm(4), mat: skin }).center([0, view.y, z + mm(2)]),
  ] : []
  const face = z + mm(13), straps = [0.1, 0.9].map((k) => {
    const y = low + h * k
    return [box("strap", { size: [w * 0.66, mm(38), mm(5)], round: mm(2), mat: iron }).center([w * 0.17, y, face + mm(2)]), ...[0, 1, 2].map((i) => cyl("rivet", { radius: mm(6), height: mm(5), round: mm(2), mat: iron }).lay("front").center([w * (0.44 - i * 0.22), y, face + mm(6)]))]
  })
  const hold = [-w / 2 + mm(68), low + h * 0.46], lever = [1, -1].map((s) => {
    const near = s > 0 ? face : z - mm(13), out = (d) => near + s * d
    return [box("plate", { size: [mm(38), mm(190), mm(5)], round: mm(2), mat: iron }).center([hold[0], hold[1] - mm(25), out(mm(2))]), limb("lever", { path: [[hold[0], hold[1], out(0)], [hold[0], hold[1], out(mm(44))], [hold[0] + mm(50), hold[1] + mm(3), out(mm(52))], [hold[0] + mm(112), hold[1] - mm(5), out(mm(48))]], radius: mm([9, 9, 8, 9]), mat: brass })]
  })
  const leaf = group("leaf", [...planks, ...ledges, ...pane, ...straps.flat(), ...lever.flat()]).hinge("left", [0, 110])
  return group("door", [...jambs, head, sill, leaf]).measure("clear", jambs[0].right, jambs[1].left)
}
