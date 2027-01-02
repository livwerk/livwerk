import { cosd, cyl, group, limb, mm, sind } from "livwerk"
import { timber } from "./skins.js"

export const part = {
  name: "Workshop stool",
  provide: "furniture.stool",
  note: "Round seat on three splayed legs",
  params: {
    height: { value: 0.62, min: 0.35, max: 0.85, unit: "m" },
    radius: { value: 0.17, min: 0.13, max: 0.25, unit: "m" },
    wood: { value: "ash", note: "Kind of wood" },
  },
  physics: { density: 650, friction: 0.5 },
}

export default ({ height, radius, wood }) => {
  const skin = timber(wood, "oiled"), thick = mm(36), foot = radius * 1.12, under = height - thick
  const seat = cyl("seat", { radius, height: thick, round: mm(9), mat: skin }).at([0, under, 0])
  const on = (i, k) => { const r = radius * 0.62 + (foot - radius * 0.62) * k, a = i * 120 + 30; return [r * sind(a), under * (1 - k) + mm(6) * (1 - k), r * cosd(a)] }
  const legs = [0, 1, 2].map((i) => limb("leg", { key: i + 1, path: [on(i, 0), on(i, 0.45), on(i, 1)], radius: mm([14, 18, 12]), mat: skin }))
  const rungs = [0, 1, 2].map((i) => limb("rung", { key: i + 1, path: [on(i, 0.58 + 0.07 * i), on((i + 1) % 3, 0.58 + 0.07 * i)], radius: mm(9), mat: skin }))
  return group("stool", [seat, ...legs, ...rungs])
}
