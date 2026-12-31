---
title: Trees and buildings
description: Growing trees, fitting windows, stairs and roofs.
section: advanced
order: 6
---

## Trees

`livwerk.mesh.tree` grows a tree. Give it a height, a seed and some leaves:

```js livwerk
import { cyl, livwerk, look } from "livwerk"

livwerk.mesh.tree({
  id: "maple", height: 6.4, seed: 5, fine: 1.4, flare: 0.8,
  bark: look({ color: "#6b5645", rough: 0.95, on: { noise: [12, 90], color: "#463729", mix: 0.6, bump: 3 } }).mat,
  leaf: { many: 7000, size: 0.1, colors: [[0.42, 0.03, 0.02], [0.9, 0.3, 0.05]] },
})
cyl("ground", { radius: 2.6, height: 0.12, round: 0.05, through: true }).look({ color: "#7f8f57", rough: 0.95, on: { noise: 300, color: "#a2683a", mix: 0.5 } }).at([0, -0.1, 0])
```

![A maple tree in autumn colors on a patch of grass](/docs/trees-and-buildings-1.webp)

For other species, control two things. `stems` lists the paths of the trunk and main limbs. `crown` lists the clouds the twigs grow into. A pine is a straight stem with flat, wide clouds stacked up; a bare winter tree has clouds and almost no leaves. `livwerk help tree` prints complete recipes for a pine and a bare tree.

Colors in `livwerk.*` commands are linear RGB from 0 to 1, not hex strings.

## Buildings

Walls are boxes with openings subtracted. Name each cutter, then fit something into the hole it leaves:

```js livwerk
import { assemble, box, group, look } from "livwerk"

const plaster = look({ color: "#e9dfcc", rough: 0.9, on: { noise: 300, color: "#cfc1a6", mix: 0.35 } })
const wall = box("wall", { size: [5, 2.8, 4], round: 0, mat: plaster })
wall.subtract(
  box("room", { size: [4.4, 2.6, 3.4], round: 0 }).at([0, 0.1, 0]),
  box("opening", { size: [1.6, 1.2, 1], round: 0 }).center([0.9, 1.5, 2]),
  box("doorway", { size: [0.95, 2.05, 1], round: 0 }).at([-1.2, 0.02, 2]),
)
const casement = ({ width, height }) => group("window", [
  ...[-1, 0, 1].map((s) => box("bar", { size: [0.05, height, 0.07] }).center([s * (width - 0.05) / 2, 0, 0])),
  ...[-1, 1].map((s) => box("rail", { size: [width, 0.05, 0.07] }).center([0, s * (height - 0.05) / 2, 0])),
  box("glass", { size: [width - 0.06, height - 0.06, 0.01], round: 0 }).look({ color: "#ffdc9f", glow: { color: "#ffc877", power: 0.8 } }).center([0, 0, 0]),
], { mat: { color: "#f4efe4", rough: 0.5 } })
const door = ({ width, height }) => box("door", { size: [width, height, 0.06] }).look({ color: "#2f5d50", rough: 0.4 })

assemble("house", [wall], [
  { fit: [casement, wall.hole("opening")], gap: 0.01 },
  { fit: [door, wall.hole("doorway")], gap: 0.01 },
  { roof: wall, shape: "hip", pitch: 32, eave: 0.4, along: "left", mat: { color: "#7d4238", rough: 0.8, on: { grid: [240, 180], shift: 0.5, gap: 10, color: "#5a2f28" } } },
])
```

![A small plastered house with a hipped roof, a lit window and a green door](/docs/trees-and-buildings-2.webp)

Resize the opening and the window is rebuilt to fit. `roof` takes the shape (`gable`, `hip` or `flat`), the pitch and the overhang, and covers whatever walls you give it.

Two more rules help inside buildings:

- `{ stair: [lowerFloor, upperFloor.hole("stairwell")] }` builds a stair between two floors. It turns a corner when a straight flight does not fit.
- `{ route: [tank.hole("outlet"), drain.top], radius: 0.02 }` runs a pipe between two points and goes around obstacles.

`stone.rock` makes loose stones and `stone.weather` wears down edges. Combine them with `crowd` for walls, ruins and streets.
