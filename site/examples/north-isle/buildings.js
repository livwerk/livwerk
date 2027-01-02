import { ball, box, cyl, group, lathe, look, plate, rod } from "livwerk"

const PAINT = { red: "#8e2f25", white: "#d9d6cc", ochre: "#b98a3c" }
const trim = look({ color: "#e4e1d8", rough: 0.6 }), slate = look({ color: "#3d4246", rough: 0.75, on: { grid: [300, 220], shift: 0.5, gap: 8, color: "#2a2e31", bump: 5 } })
const stone = look({ color: "#87837a", rough: 0.95, on: { noise: 300, bump: 10, mix: 0.5, color: "#6c685f" } }), iron = look({ color: "#26282a", rough: 0.5, metal: 0.6 })
const pane = look({ color: "#24313a", rough: 0.08 }), lamplit = look({ color: "#ffd9a0", glow: { color: "#ffb765", power: 2.2 } })
const boards = (color) => look({ color, rough: 0.8, on: { grid: [150, 6000], gap: 7, color: "#3a2a22", bump: 5, mix: 0.6 } })
const oak = look({ color: "#a98458", rough: 0.6, on: { grid: [140, 1900], shift: 0.5, gap: 3, color: "#6b4e31", bump: 1 } })

const gable = (wide, high, deep, mat) => plate("gable", { outline: [[-wide / 2, 0], [wide / 2, 0], [0, high]], depth: deep, round: 0, mat })
const roof = (wide, high, deep, mat, thick = 0.16) => {
  const out = 0.45, drop = out * high / (wide / 2), x = wide / 2 + out
  return plate("roof", { outline: [[-x, -drop], [0, high], [x, -drop], [x, -drop + thick], [0, high + thick * 1.25], [-x, -drop + thick]], depth: deep, round: 0, mat })
}
const window = (name, w, h, glass = pane) => group(name, [
  box("glass", { size: [w, h, 0.04], round: 0, mat: glass }).center([0, 0, 0]),
  ...[-1, 1].flatMap((s) => [box("side", { size: [0.09, h + 0.16, 0.1], round: 0, mat: trim }).center([s * (w / 2 + 0.02), 0, 0.03]), box("rail", { size: [w + 0.14, 0.09, 0.1], round: 0, mat: trim }).center([0, s * (h / 2 + 0.03), 0.03])]),
  box("bar", { size: [0.045, h, 0.07], round: 0, mat: trim }).center([0, 0, 0.02]),
  box("cross", { size: [w, 0.045, 0.07], round: 0, mat: trim }).center([0, h * 0.12, 0.02]),
])

const W = 7.2, D = 5.6, H = 2.9, FLOOR = 0.5, T = 0.18
export const house = (tint) => {
  const clad = boards(PAINT[tint])
  const base = box("base", { size: [W + 0.1, FLOOR + 0.6, D + 0.1], round: 0, mat: stone }).at([0, -0.6, 0])
  const shell = box("shell", { size: [W, H, D], round: 0, mat: clad }).at([0, FLOOR, 0]).subtract(
    box("room", { size: [W - T * 2, H - 0.02, D - T * 2], round: 0 }).at([0, FLOOR + 0.02, 0]),
    box("way in", { size: [0.98, 2.06, 1], round: 0 }).at([-0.6, FLOOR + 0.02, D / 2]),
    ...[1.9, -2.5].map((x) => box("front light", { size: [1.05, 1.2, 1], round: 0 }).center([x, FLOOR + 1.55, D / 2])),
    ...[-1.9, 1.9].map((x) => box("back light", { size: [1.05, 1.2, 1], round: 0 }).center([x, FLOOR + 1.55, -D / 2])),
  )
  const clear = look({ color: "#a9bcc4", rough: 0.05, alpha: 0.25 })
  const lights = [[1.9, D / 2 - 0.06, 0], [-2.5, D / 2 - 0.06, 0], [-1.9, -D / 2 + 0.06, 180], [1.9, -D / 2 + 0.06, 180]].map(([x, z, spin], i) => window("window " + i, 1.05, 1.2, clear).center([x, FLOOR + 1.55, z], { spin }))
  const door = box("door", { size: [0.94, 2.02, 0.06], round: 0, mat: { color: "#2e4a45", rough: 0.5 } }).at([-0.6, FLOOR + 0.03, D / 2 - 0.05]).hinge("left", [0, 100])
  const knob = ball("knob", { radius: 0.035, mat: iron }).on(door.front.slide({ right: "78%" }))
  const top = FLOOR + H, high = 2.9
  return [
    base, shell, ...lights, door, knob,
    gable(W, high, D - 0.02, clad).at([0, top, 0]),
    roof(W, high, D + 0.9, slate).pin([0, top, 0], { by: "origin" }),
    box("ceiling", { size: [W - T * 2, 0.05, D - T * 2], round: 0, mat: oak }).at([0, top - 0.06, 0]),
    box("chimney", { size: [0.7, 1.9, 0.7], round: 0, mat: stone }).at([1.3, top + high - 1.1, -0.5]),
    box("step", { size: [1.7, 0.22, 0.8], round: 0.02, mat: stone }).at([-0.6, 0.1, D / 2 + 0.42]),
    box("sill", { size: [1.9, 0.35, 1.3], round: 0.02, mat: stone }).at([-0.6, -0.24, D / 2 + 0.7]),
  ]
}

export const furniture = (tint) => {
  const at = (x, z) => [x, FLOOR + 0.06, z], cloth = look({ color: { red: "#3f5f78", white: "#a5432f", ochre: "#54683f" }[tint], rough: 0.95 })
  const legs = (w, d, h, r) => [-1, 1].flatMap((a) => [-1, 1].map((b) => rod("leg", { radius: r, height: h, mat: oak }).at([a * (w / 2 - 0.06), 0, b * (d / 2 - 0.06)])))
  const table = group("table", [...legs(1.5, 0.85, 0.72, 0.035), box("top", { size: [1.5, 0.045, 0.85], round: 0.01, mat: oak }).at([0, 0.72, 0])])
  const chair = (n) => group("chair " + n, [...legs(0.44, 0.44, 0.45, 0.02), box("seat", { size: [0.44, 0.035, 0.44], round: 0.01, mat: oak }).at([0, 0.45, 0]), box("back", { size: [0.42, 0.5, 0.03], round: 0.01, mat: oak }).at([0, 0.5, -0.2])])
  const bed = group("bed", [box("frame", { size: [1.0, 0.32, 2.05], round: 0.02, mat: oak }).at([0, 0, 0]), box("blanket", { size: [0.96, 0.2, 1.6], round: 0.07, mat: cloth }).at([0, 0.3, 0.2]), box("pillow", { size: [0.7, 0.14, 0.38], round: 0.06, mat: trim }).at([0, 0.32, -0.78]), box("head", { size: [1.04, 0.9, 0.05], round: 0.02, mat: oak }).at([0, 0, -1.04])])
  const stove = group("stove", [box("body", { size: [0.62, 0.72, 0.5], round: 0.02, mat: iron }).at([0, 0.14, 0]), box("fire", { size: [0.34, 0.24, 0.02], round: 0, mat: lamplit }).center([0, 0.5, 0.255]), ...legs(0.6, 0.48, 0.15, 0.025), cyl("pipe", { radius: 0.07, height: 2.0, mat: iron }).at([0, 0.85, -0.05])])
  const shelf = group("shelf", [box("case", { size: [1.3, 1.7, 0.3], round: 0, mat: oak }).at([0, 0, 0]).subtract(...[0.08, 0.62, 1.16].map((y) => box("bay", { size: [1.2, 0.46, 0.3], round: 0 }).at([0, y, 0.05]))), ...[0, 1, 2, 3, 4, 5].map((i) => box("book", { size: [0.06, 0.26 + (i % 3) * 0.03, 0.18], round: 0, mat: { color: ["#7a2e26", "#2f4a5c", "#b08a3e"][i % 3], rough: 0.8 } }).at([-0.5 + i * 0.075, 0.62, 0.02]))])
  return [
    box("floor", { size: [W - T * 2, 0.05, D - T * 2], round: 0, mat: oak }).at([0, FLOOR + 0.01, 0]),
    box("rug", { size: [2.3, 0.015, 1.5], round: 0, mat: cloth }).at(at(1.5, 0.4)),
    table.at(at(1.9, 1.5)), chair(1).at(at(1.9, 0.75), { spin: 0 }), chair(2).at(at(1.1, 1.5), { spin: 90 }),
    bed.at(at(-2.8, -1.4)), stove.at(at(1.3, -2.2)), shelf.at(at(-0.6, -2.4)),
    group("lamp", [cyl("cord", { radius: 0.008, height: 0.7, mat: iron }).at([0, 0, 0]), lathe("shade", { profile: [[0.02, 0], [0.19, -0.16], [0.17, -0.16], [0.02, -0.02]], mat: iron }).pin([0, 0.02, 0], { by: "origin" }), ball("bulb", { radius: 0.055, mat: lamplit }).center([0, -0.1, 0])]).pin([1.7, FLOOR + H - 0.75, 0.9], { by: "origin" }),
  ]
}

export const barn = () => {
  const clad = boards(PAINT.red), wide = 9, deep = 14, tall = 3.6
  return [
    box("base", { size: [wide + 0.1, 1, deep + 0.1], round: 0, mat: stone }).at([0, -0.6, 0]),
    box("walls", { size: [wide, tall, deep], round: 0, mat: clad }).at([0, 0.4, 0]),
    gable(wide, 3.8, deep - 0.02, clad).at([0, 0.4 + tall, 0]),
    roof(wide, 3.8, deep + 0.9, slate).pin([0, 0.4 + tall, 0], { by: "origin" }),
    ...[-1, 1].map((s) => box("leaf", { size: [1.5, 2.9, 0.09], round: 0, mat: trim }).at([s * 0.78, 0.42, deep / 2 + 0.04])),
    ...[-4, 0, 4].flatMap((z) => [-1, 1].map((s) => window("light", 0.8, 0.8).center([s * (wide / 2 + 0.01), 2.6, z], { spin: s * 90 }))),
  ]
}

export const boathouse = () => {
  const clad = boards(PAINT.ochre)
  return [
    ...[-2, 2].flatMap((x) => [-4, 0, 4, 9].map((z) => cyl("pile", { radius: 0.14, height: 4, mat: oak }).at([x, -3.6, z]))),
    box("deck", { size: [5.4, 0.2, 15], round: 0, mat: oak }).at([0, 0.4, 2.5]),
    box("walls", { size: [4.6, 2.6, 8.4], round: 0, mat: clad }).at([0, 0.6, -0.4]),
    gable(4.6, 2, 8.38, clad).at([0, 3.2, -0.4]),
    roof(4.6, 2, 9, slate).pin([0, 3.2, -0.4], { by: "origin" }),
    box("gate", { size: [2.7, 2.2, 0.08], round: 0, mat: trim }).at([0, 0.62, 3.84]),
  ]
}

export const church = () => {
  const clad = look({ color: "#dcdad2", rough: 0.75, on: { grid: [6000, 170], gap: 6, color: "#a9a79f", bump: 4 } }), dark = look({ color: "#2b2e31", rough: 0.7 })
  return [
    box("base", { size: [8.3, 1.2, 17.3], round: 0, mat: stone }).at([0, -0.6, 0]),
    box("nave", { size: [8, 5, 13], round: 0, mat: clad }).at([0, 0.6, -2]),
    gable(8, 4.6, 12.98, clad).at([0, 5.6, -2]),
    roof(8, 4.6, 13.7, dark).pin([0, 5.6, -2], { by: "origin" }),
    box("tower", { size: [3.8, 11, 3.8], round: 0, mat: clad }).at([0, 0.6, 6.2]),
    lathe("spire", { profile: [[3, 0], [1.9, 1], [0, 9.5]], segs: 4, mat: dark }).pin([0, 11.6, 6.2], { by: "origin", spin: 45 }),
    rod("cross", { radius: 0.05, height: 1.6, mat: iron }).at([0, 21, 6.2]), box("arm", { size: [0.8, 0.09, 0.09], round: 0, mat: iron }).center([0, 22.1, 6.2]),
    box("door", { size: [1.7, 2.9, 0.1], round: 0, mat: { color: "#5a3a26", rough: 0.6 } }).at([0, 0.62, 8.12]),
    ...[-6, -2.6, 0.8].flatMap((z) => [-1, 1].map((s) => window("light", 0.95, 2.5).center([s * 4.01, 3.4, z], { spin: s * 90 }))),
  ]
}

export const lighthouse = () => [
  cyl("plinth", { radius: 4, height: 1.6, mat: stone }).at([0, -0.7, 0]),
  lathe("tower", { profile: [[2.9, 0], [2.3, 7], [1.95, 15]], segs: 40, mat: { color: "#dedbd2", rough: 0.7 } }).at([0, 0.9, 0]),
  ...[3.5, 9.5].map((y) => lathe("band", { profile: [[2.66 - (y - 3.5) * 0.072, 0], [2.48 - (y - 3.5) * 0.06, 2.6]], segs: 40, mat: { color: "#a33226", rough: 0.6 } }).at([0, 0.9 + y, 0])),
  cyl("gallery", { radius: 2.7, height: 0.18, mat: iron }).at([0, 15.9, 0]),
  ...Array.from({ length: 16 }, (_, i) => rod("post", { radius: 0.025, height: 1, mat: iron }).at([2.6 * Math.sin(i * Math.PI / 8), 16.05, 2.6 * Math.cos(i * Math.PI / 8)])),
  cyl("lantern", { radius: 1.25, height: 2.2, mat: pane }).at([0, 16.05, 0]), cyl("lamp", { radius: 0.4, height: 1.1, mat: lamplit }).at([0, 16.5, 0]),
  lathe("cap", { profile: [[1.6, 0], [1.1, 0.7], [0, 1.15]], segs: 40, mat: { color: "#a33226", rough: 0.5 } }).at([0, 18.25, 0]),
  box("door", { size: [1, 2.1, 0.3], round: 0, mat: { color: "#2e4a45", rough: 0.5 } }).at([0, 0.9, 2.8]),
]