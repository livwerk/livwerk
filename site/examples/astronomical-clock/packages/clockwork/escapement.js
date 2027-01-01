import { box, cosd, cyl, group, lathe, mm, plate, rod, sind, tube } from "livwerk"
import { escape } from "./teeth.js"

export const gravity = 9.81
export const pendulum = (period) => (gravity * period ** 2) / (4 * Math.PI ** 2)

export const REST = 45 - (0.03 * 180) / Math.PI - 0.5

export function escapeWheel({ teeth, radius, thick, bore, mat }) {
  const depth = radius * 0.17, rim = radius - depth - radius * 0.08, hub = radius * 0.24
  const window = (i) => {
    const mid = i * 72 + 36, half = 36 - 7
    const on = (r, a) => [-r * sind(a), r * cosd(a)]
    return [...Array.from({ length: 7 }, (_, k) => on(rim, mid - half + (half * k) / 3)), ...Array.from({ length: 4 }, (_, k) => on(hub, mid + half * 0.6 - (half * 1.2 * k) / 3))]
  }
  const hole = Array.from({ length: 24 }, (_, k) => [(bore / 2) * cosd(k * 15), (bore / 2) * sind(k * 15)])
  return plate("escape teeth", { outline: escape({ teeth, radius, depth }), depth: thick, round: 0, holes: [hole, ...[0, 1, 2, 3, 4].map(window)], mat }).pin([0, 0, 0], { by: "origin" })
}

export function pallets({ radius, thick, steel, ruby }) {
  const w = radius * 0.055, t = thick / 2, tip = radius * Math.SQRT1_2
  const arm = (s) => tube("pallet arm", {
    key: s > 0 ? "left" : "right", section: [[-w, -t], [w, -t], [w, t], [-w, t]], up: [0, 0, 1], mat: steel,
    path: [[0, 0, 0], [s * radius * 0.42, radius * 0.06, 0], [s * radius * 0.84, -radius * 0.2, 0], [s * (tip + radius * 0.19), -tip + radius * 0.19, 0]],
  })
  const stone = (s) => box("pallet", { key: s > 0 ? "left" : "right", size: [radius * 0.06, radius * 0.3, thick * 1.1], round: radius * 0.008, mat: ruby })
    .center([0, 0, 0]).frame({ at: [s * (tip + radius * 0.15 * Math.SQRT1_2), -tip + radius * 0.15 * Math.SQRT1_2, 0], up: [s * Math.SQRT1_2, Math.SQRT1_2, 0], front: [0, 0, 1] })
  return [arm(1), arm(-1), stone(1), stone(-1)]
}

export function bob({ length, radius, z, brass, steel }) {
  const shaft = rod("pendulum rod", { radius: mm(1.6), height: length - radius * 0.7, mat: steel }).at([0, -length + radius * 0.7, z])
  const lens = lathe("bob", {
    profile: [[0, -radius * 0.2], [radius * 0.5, -radius * 0.165], [radius * 0.85, -radius * 0.075], [radius, 0], [radius * 0.85, radius * 0.075], [radius * 0.5, radius * 0.165], [0, radius * 0.2]], curve: false, mat: brass,
  }).lay("front").center([0, -length, z])
  const rings = [0.34, 0.62].map((k) => lathe("bob ring", { profile: [[radius * k, 0], [radius * (k + 0.03), 0], [radius * (k + 0.03), radius * 0.03], [radius * k, radius * 0.03], [radius * k, 0]], mat: steel }).lay("front").center([0, -length, z + radius * (0.2 - k * k * 0.14)]))
  const nut = cyl("rating nut", { radius: mm(3.4), height: mm(5), round: mm(0.5), mat: brass }).at([0, -length - radius - mm(6), z])
  const screw = rod("rating screw", { radius: mm(1), height: mm(12), mat: steel }).at([0, -length - radius - mm(9), z])
  return [shaft, lens, ...rings, nut, screw]
}
