import { ball, both, box, chain, crowd, cyl, group, lathe, limb, look, params, rod, rope, solid, torus } from "livwerk"

const { wide, high, seat: low, cord, timber: wood } = params({
  wide: { value: 2, min: 1.5, max: 2.8, unit: "m", note: "Distance between the two frames" },
  high: { value: 2.15, min: 1.8, max: 2.8, unit: "m", note: "Height of the beam" },
  seat: { value: 0.46, min: 0.35, max: 0.6, unit: "m", note: "Height of the seat above the ground" },
  cord: { value: 0.012, min: 0.008, max: 0.018, unit: "m", note: "Rope radius" },
  timber: { value: "#8a6242", note: "Wood color" },
})
const log = look({ color: wood, rough: 0.82, on: [{ noise: [5, 130], color: "#54371f", mix: 0.55, bump: 0.5 }, { foot: 320, color: "#4d4a36", mix: 0.5 }], each: { color: 0.05 } })
const plank = look({ color: "#b98453", rough: 0.55, coat: 0.15, on: [{ noise: [4, 110], color: "#855532", mix: 0.5 }, { edge: 5, color: "#dcb88c", mix: 0.5 }] })
const hemp = look({ color: "#c8a877", rough: 0.95, on: { noise: 5, color: "#9b7c4f", mix: 0.45 } })
const iron = look({ color: "#33363a", metal: 0.85, rough: 0.5 })
const grass = look({ color: "#6f8a45", rough: 0.97, on: [{ noise: 260, color: "#566f34", mix: 0.6 }, { noise: 30, color: "#8a9d55", mix: 0.35, bump: 2 }] })

const lawn = cyl("lawn", { radius: 1.9, height: 0.09, round: 0.035, mat: grass }).at([0, -0.09, 0])
ball("worn patch", { radius: [0.5, 0.02, 0.66], noise: { amount: 0.012, freq: 7 }, mat: look({ color: "#8d7450", rough: 1, on: [{ noise: 60, color: "#70592f", mix: 0.5 }, { noise: 240, color: "#7c7a45", mix: 0.45 }] }) }).center([0, -0.008, 0], { through: true })

const top = high - 0.05, reach = 0.62
const frames = both((side, s) => {
  const x = s * wide / 2
  const legs = [1, -1].map((z) => limb("leg", { path: [[x + s * 0.13, -0.04, z * reach], [x + s * 0.06, top * 0.5, z * reach * 0.49], [x, top + 0.07, -z * 0.03]], radius: [0.05, 0.046, 0.041], through: true, mat: log }))
  const tie = limb("tie", { path: [[x + s * 0.095, 0.62, reach * 0.8], [x + s * 0.09, 0.615, 0], [x + s * 0.095, 0.62, -reach * 0.8]], radius: [0.029, 0.032, 0.029], through: true, mat: log })
  const lash = [0, 1, 2, 3].map((i) => torus("lashing", { radius: 0.066 - i * 0.002, tube: 0.0075, mat: hemp }).lay("left").center([x - s * (0.03 - i * 0.0145), top + 0.005, 0], { through: true }))
  return group(side + " frame", [...legs, tie, ...lash])
})
const beam = limb("beam", { path: [[-wide / 2 - 0.2, top, 0], [0, top + 0.012, 0], [wide / 2 + 0.2, top, 0]], radius: [0.052, 0.058, 0.053], through: true, mat: log })

const hold = 0.235, board = 0.036
const seat = box("seat", { size: [0.6, board, 0.215], round: 0.011, mat: plank }).center([-0.12, low, 0], { float: true })
const eye = (name, x, y) => torus(name, { radius: 0.021, tube: 0.0052, mat: iron }).lay("front").center([x, y, 0], { through: true })
export const ropes = both((side, s) => {
  const x = -0.12 + s * hold, hook = eye("eye bolt", x, top - 0.069)
  const knot = ball("knot", { radius: [cord * 2.1, cord * 1.9, cord * 2.1], mat: hemp }).center([x, low - board / 2 - cord * 1.3, 0], { through: true })
  const wrap = torus("whipping", { radius: cord * 1.15, tube: cord * 0.42, mat: hemp }).center([x, low + board / 2 + cord * 0.4, 0], { through: true })
  const line = rope("rope", { from: [x, top - 0.088, 0], to: seat.top.slide({ [side]: hold }), radius: cord, twist: true, damp: 0.25, mat: hemp })
  return { hook, knot, wrap, line }
})

const lx = wide / 2 - 0.24, lantern = (() => {
  const y = top - 0.52
  const tin = look({ color: "#2f4a46", metal: 0.35, rough: 0.48, on: { edge: 3, color: "#9b7b4a", mix: 0.5 } })
  const base = lathe("base", { profile: [[0, 0], [0.05, 0], [0.054, 0.006], [0.05, 0.016], [0.044, 0.02], [0, 0.02]], mat: tin }).at([lx, y - 0.16, 0], { float: true })
  const glass = cyl("glass", { radius: 0.037, height: 0.084, mat: { color: "#fff1d6", clear: 0.9, rough: 0.08, ior: 1.2 } }).on(base, { sink: 0.001 })
  const flame = ball("flame", { radius: [0.0085, 0.019, 0.0085], mat: { color: "#ffd9a0", rough: 0.6, glow: { color: "#ffb45e", power: 14 } } }).center([lx, y - 0.1, 0], { through: true })
  const wick = cyl("candle", { radius: 0.015, height: 0.026, round: 0.002, mat: { color: "#efe4cc", rough: 0.6, soft: 1 } }).center([lx, y - 0.13, 0], { through: true })
  const cap = lathe("cap", { profile: [[0, 0], [0.047, 0], [0.05, 0.005], [0.034, 0.024], [0.014, 0.034], [0.012, 0.046], [0, 0.049]], mat: tin }).at([lx, y - 0.057, 0], { float: true })
  const bars = [0, 1, 2, 3].map((i) => rod("bar", { radius: 0.0023, height: 0.088, mat: tin }).center([lx + 0.043 * Math.cos(i * Math.PI / 2 + 0.78), y - 0.098, 0.043 * Math.sin(i * Math.PI / 2 + 0.78)], { through: true }))
  const ring = torus("ring", { radius: 0.0105, tube: 0.0022, mat: tin }).lay("front").center([lx, y - 0.0005, 0], { through: true })
  return { ring, body: group("lantern", [base, glass, flame, wick, cap, ...bars, ring]) }
})()
eye("lantern hook", lx, top - 0.066)
export const links = chain("chain", { from: [lx, top - 0.083, 0], to: lantern.ring.top, link: 0.026, wire: 0.0026, damp: 0.25, mat: iron })

const blade = (name, lean, tone) => {
  const rows = [[0, 0, 0.0017], [lean * 0.35, 0.034, 0.0013], [lean, 0.062, 0]], pos = [], tris = []
  rows.forEach(([x, y, r]) => (r ? [[x + r, y, -r * 0.6], [x - r, y, -r * 0.6], [x, y, r * 0.6]] : [[x, y, 0]]).forEach((p) => pos.push(p)))
  for (let i = 0; i < 3; i++) { const j = (i + 1) % 3; tris.push([i, j, j + 3], [i, j + 3, i + 3], [i + 3, j + 3, 6]) }
  tris.push([0, 2, 1])
  return solid(name, { pos, tris, mat: look({ color: tone, rough: 0.9, each: { color: 0.12 } }) })
}
const feet = [1, -1].flatMap((s) => [1, -1].map((z) => ({ path: [[s * (wide / 2 + 0.13), z * reach], [s * (wide / 2 + 0.128), z * reach * 0.97]], width: 0.15 })))
crowd("grass", [[blade("blade", 0.014, "#7d9a4a"), 3], [blade("bent blade", 0.034, "#8fa658"), 2]], { on: lawn.top, count: 9000, scale: [0.6, 1.5], turn: "any", lean: 10, sink: 0, clump: 0.45, avoid: [{ path: [[-0.1, -0.5], [-0.1, 0.5]], width: 0.52 }, ...feet], seed: 4 })

seat.physics({ mass: 2.4, friction: 0.7 })
lantern.body.physics({ mass: 0.7 })
export const swinging = group("swing", [seat, ...[ropes.left, ropes.right].flatMap(({ knot, wrap }) => [knot, wrap])])
const lamp = lantern.body
export { beam, lamp, lawn, frames }
