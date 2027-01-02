<!-- building; architecture -->
# Buildings, terrain, rocks

Walls are boxes with named openings cut out; fit a window or door into each hole. A maker function receives the size of the opening.

fit: [({ width, height }) => piece, wall.hole("opening")]
roof: wall, shape: "gable" | "hip" | "flat", pitch: degrees
stair: [lowerFloor, upperFloor.hole("stairwell")]
route: [tank.hole("outlet"), drain.top], radius

## house: walls, windows, roofs, stairs, pipes
<!-- house; wall; roof; stairs; window in a wall -->

```js
import { assemble, box, look } from "livwerk"

const plaster = look({ color: "#e9dfcc", rough: 0.9 })
const wall = box("wall", { size: [5, 2.8, 4], round: 0, mat: plaster })
wall.subtract(
  box("room", { size: [4.4, 2.6, 3.4], round: 0 }).at([0, 0.1, 0]),
  box("opening", { size: [1.6, 1.2, 1], round: 0 }).center([0.9, 1.5, 2]),
  box("doorway", { size: [0.95, 2.05, 1], round: 0 }).at([-1.2, 0.02, 2]),
)
const pane = ({ width, height }) => box("window", { size: [width, height, 0.05], mat: { color: "#ffdc9f", glow: "#ffc877" } })
const door = ({ width, height }) => box("door", { size: [width, height, 0.06], mat: { color: "#2f5d50", rough: 0.4 } })
assemble("house", [wall], [
  { fit: [pane, wall.hole("opening")], gap: 0.01 },
  { fit: [door, wall.hole("doorway")], gap: 0.01 },
  { roof: wall, shape: "hip", pitch: 32, eave: 0.4, mat: { color: "#7d4238", rough: 0.8 } },
])
```

More rules for assemble:
- roof: one or more walls; also eave overhang, gutter.
- stair: turns a corner when a straight flight does not fit; width, side, guard.
- route: a pipe that goes around obstacles; loose: true allows diagonals.

## ground: rocks, terrain, wear, planting
<!-- terrain; rocks; pebbles; garden; weathered stone -->

Make two or three stone.rock seeds and scatter them with crowd:

```js
import { crowd, cyl, livwerk, look, solid } from "livwerk"

const gray = look({ color: "#8c8880", rough: 0.95 })
const ground = cyl("ground", { radius: 3, height: 0.1, mat: { color: "#7f8f57", rough: 0.95 } })
const rock = (k) => {
  livwerk.stone.rock({ id: "rock" + k, size: [0.4, 0.25, 0.3], seed: k + 1, mat: gray.mat })
  return solid("rock" + k)
}
crowd("rocks", rock, { vary: 3, count: 40, on: ground, gap: 0.1, scale: [0.5, 1.4], turn: "any", sink: 0.01, seed: 4 })
```

Terrain from a height file: help mesh.heightfield. Wear and cracks: help stone.weather. Planting beds by light and water: help garden.
