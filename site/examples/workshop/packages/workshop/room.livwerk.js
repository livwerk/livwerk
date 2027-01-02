import { box, group, look, mm } from "livwerk"
import Door from "./door.livwerk.js"
import { timber } from "./skins.js"
import Window from "./window.livwerk.js"

export const part = {
  name: "Workshop room",
  provide: "building.room",
  note: "Floor, back wall with windows, side wall with a door; open to the front and the right. Origin in the middle of the floor",
  params: {
    width: { value: 4.8, min: 3, max: 9, unit: "m" },
    depth: { value: 3.6, min: 2.4, max: 7, unit: "m" },
    height: { value: 2.75, min: 2.3, max: 4, unit: "m" },
    windows: { value: 2, min: 0, max: 4, step: 1 },
    sill: { value: 1.12, min: 0.4, max: 1.6, unit: "m", note: "Height of the windows above the floor" },
    beams: { value: true, note: "Ceiling beams" },
    walls: { value: "#e3d9c4", role: "plaster" },
    floor: { value: "oak", note: "Kind of wood" },
  },
  slots: { window: { type: "opening.window" }, door: { type: "opening.door" } },
  goals: { clear: { by: "depth", note: "Clear depth from the wall to the front edge" } },
  physics: { density: 900 },
}

export default ({ width, depth, height, windows, sill, beams, walls, floor }, { window: Win = Window, door: Entry = Door }) => {
  const t = mm(160), plaster = look({ color: walls, rough: 0.92, on: [{ noise: [700, 500], color: "#cdbfa4", mix: 0.45 }, { noise: [60, 90], color: "#efe8d8", mix: 0.3, bump: 1.2 }] }), wood = timber(floor, "oiled"), pine = timber("pine")
  const rows = Math.round(depth / 0.16), each = depth / rows, boards = Array.from({ length: rows }, (_, i) => {
    const z = -depth / 2 + (i + 0.5) * each, cut = width * (0.3 + 0.4 * ((i * 0.38) % 1)), long = [cut, width - cut]
    return long.map((w, k) => box("floor board", { key: i * 2 + k + 1, size: [w - mm(1.5), mm(28), each - mm(1.5)], round: mm(2), mat: wood }).at([k ? -width / 2 + w / 2 : width / 2 - w / 2, -mm(28), z]))
  }).flat()
  const base = box("slab", { size: [width + t, mm(120), depth + t], round: mm(4), mat: look({ color: "#8f8a80", rough: 0.9 }) }).at([t / 2, -mm(148), -t / 2])
  const back = box("back wall", { size: [width + t, height, t], round: 0, mat: plaster }).at([t / 2, 0, -depth / 2 - t / 2])
  const w = 1.15, h = Math.min(1.25, height - sill - 0.2), panes = Array.from({ length: windows }, (_, i) => ((i + 0.5) / windows - 0.5) * (width - 0.3))
  if (windows) back.subtract(...panes.map((x) => box("opening", { size: [w, h, 1], round: 0 }).center([x, sill + h / 2, -depth / 2])))
  const side = box("side wall", { size: [t, height, depth], round: 0, mat: plaster }).at([width / 2 + t / 2, 0, 0]), gap = [1, 2.06], dz = depth / 2 - 0.95
  side.subtract(box("doorway", { size: [1, gap[1], gap[0]], round: 0 }).at([width / 2, 0, dz], { float: true }))
  const wins = panes.map((x, i) => Win({ width: w, height: h }).named("window " + (i + 1)).at([x, sill, -depth / 2 - t + mm(50)], { spin: 180, float: true }))
  const ledges = panes.map((x) => box("window board", { size: [w + 0.16, mm(32), 0.22], round: mm(6), mat: wood }).center([x, sill - mm(12), -depth / 2 + mm(28)]))
  const entry = Entry({ width: gap[0], height: gap[1] }).named("door").at([width / 2 + t - mm(60), 0, dz], { spin: 90, float: true })
  const skirt = [box("skirting", { size: [width, mm(110), mm(18)], round: mm(4), mat: pine }).at([0, 0, -depth / 2 + mm(9)]), box("skirting", { size: [mm(18), mm(110), dz - 0.5 + depth / 2 - mm(20)], round: mm(4), mat: pine }).at([width / 2 - mm(9), 0, (dz - 0.5 - depth / 2) / 2 + mm(10)])]
  const spans = beams ? Array.from({ length: 3 }, (_, i) => box("beam", { key: i + 1, size: [mm(120), mm(150), depth + mm(60)], round: mm(10), mat: wood }).center([(0.5 - i * 0.46) * (width - 0.5), height - mm(75), mm(30)])) : []
  return group("room", [base, ...boards, back, side, ...wins, ...ledges, entry, ...skirt, ...spans]).measure("clear", depth)
}
