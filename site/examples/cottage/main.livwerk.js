import { assemble, box, look, params, tand } from "livwerk"
import window from "./window.livwerk.js"
import door from "./door.livwerk.js"

const { width, depth, eaves, pitch, walls, roof, trim } = params({
  width: { value: 6.4, min: 4.6, max: 9, unit: "m", note: "Width of the house" },
  depth: { value: 4.6, min: 3.6, max: 6, unit: "m", note: "Depth of the house" },
  eaves: { value: 2.7, min: 2.5, max: 3.6, unit: "m", note: "Wall height" },
  pitch: { value: 44, min: 25, max: 58, unit: "deg", note: "Roof pitch" },
  walls: { value: "#ece3d2", note: "Wall color" },
  roof: { value: "#7d4238", note: "Roof color" },
  trim: { value: "#2f5d50", note: "Door and shutter color" },
})
const thick = 0.3, floor = 0.24
const stone = look({ color: "#9b948a", rough: 0.9, on: { grid: [420, 160], shift: 0.5, gap: 14, color: "#7f786f", bump: 4 } })
const plaster = look({ color: walls, rough: 0.9, on: { noise: 400, color: "#d8cbb4", mix: 0.35 } })
const tiles = look({ color: roof, rough: 0.8, on: { grid: [240, 180], shift: 0.5, gap: 10, color: "#5f3029", bump: 6 } })

const plinth = box("plinth", { size: [width + 0.16, floor, depth + 0.16], round: 0.02, mat: stone })
const shell = box("shell", { size: [width, eaves, depth], round: 0, mat: plaster }).on(plinth)
const opening = (name, w, h, x, y, z) => box(name, { size: [w, h, thick * 3], round: 0 }).center([x, floor + y + h / 2, z])
const front = depth / 2, bay = width / 2 - 1.25
shell.subtract(
  box("room", { size: [width - thick * 2, eaves - 0.2, depth - thick * 2], round: 0 }).at([0, floor + 0.1, 0]),
  opening("doorway", 1, 2.05, 0, 0.02, front),
  opening("left window", 1.1, 1.15, bay, 0.9, front),
  opening("right window", 1.1, 1.15, -bay, 0.9, front),
)

assemble("house", [plinth, shell], [
  { fit: [(room) => door(room, trim), shell.hole("doorway")], gap: 0.01 },
  { fit: [(room) => window(room), shell.hole("left window")], gap: 0.01 },
  { fit: [(room) => window(room), shell.hole("right window")], gap: 0.01 },
  { roof: shell, pitch, eave: 0.35, verge: 0.25, along: "left", mat: tiles, gable: plaster, wall: thick },
])
const ridge = floor + eaves + (tand(pitch) * depth) / 2
box("chimney", { size: [0.55, 1.5, 0.55], round: 0.01, mat: stone, through: true }).at([width * 0.3, ridge - 1, -0.35])
box("step", { size: [1.5, 0.12, 0.5], round: 0.02, mat: stone }).at([0, 0, front + 0.36])
