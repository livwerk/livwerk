<!-- repeat; kit repeat; loop; array; the same thing many times; four legs -->
# Repetition

```
both((side, s) => …)                    "left", s = 1; "right", s = -1. Returns { left, right }
corners("86%", (at, i) => …)            four corners
around({ count, radius, from, span }, (at, i, deg) => …)   circle, each piece turned outward
row({ count, gap, along }, (at, i) => …)        centered line; gap is center to center
scatter({ count, seed, radius }, (at, i) => …)  random, kept apart
```

Return the piece. `at` holds placement options, not coordinates: `.on(top, at)` or `{ ...at, sink: 0.002 }`. `radius`: meters or a percentage of the target.

## circle: around and scatter on a surface
<!-- ring; petals; spokes; scatter randomly -->

```js
import { around, ball, box, cyl, rand, scatter } from "livwerk"

const cake = cyl("cake", { radius: 0.12, height: 0.07, round: 0.012, mat: { color: "#f3e6d3", rough: 0.6 } })
around({ count: 18, radius: "84%" }, (at) => ball("cherry", { radius: 0.011, mat: { color: "#8e1f2c", rough: 0.2 } }).on(cake, { ...at, sink: 0.002 }))
scatter({ count: 20, seed: 5, radius: "60%" }, (at, i) =>
  box("sprinkle", { size: [0.008, 0.002, 0.002], mat: { color: rand(i) < 0.5 ? "#c8553d" : "#2f6690" } }).on(cake, at))
```

No surface to stand on: `[r * sind(deg), y, r * cosd(deg)]`.

## rails: spindles between two paths
<!-- railing; spindles; fence; ladder -->

```js
import { box, look, row, tube } from "livwerk"

const mat = look({ color: "#8a5f3a", rough: 0.5 })
const rail = tube("rail", { path: [[-0.3, 0.32, 0], [0, 0.4, 0], [0.3, 0.32, 0]], radius: 0.014, mat })
const sill = box("sill", { size: [0.66, 0.03, 0.05], mat })
row({ count: 11, between: [[sill.top.slide({ right: 0.28 }), sill.top.slide({ left: 0.28 })], rail] },
  (from, i, to) => tube("spindle", { path: [from, to], radius: 0.006, mat }))
```

Each path is `[start, end]` or a long piece. Both must run the same way.

## surface: spirals, rings and edges on a piece
<!-- spiral; along an edge; lights around a tree -->

```js
import { along, ball, lathe } from "livwerk"

const tree = lathe("tree", { profile: [[0, 0], [0.3, 0], [0.18, 0.35], [0, 0.8]], curve: true, mat: { color: "#2f5d3a", rough: 0.9 } })
along(tree, { path: "spiral", turns: 5, count: 60, offset: 0.008 }, (at, i) =>
  ball("light", { radius: 0.01, float: true, mat: { color: "#ffd08a", glow: { color: "#ffb347", power: 2 } } }).center(at))
```

`path`: `"spiral"`, `"ring"`, `"edge"` or a list of points. Give `count` or `spacing`.

## crowd: hundreds to thousands of copies
<!-- thousands of copies; field; forest; lawn of grass; audience -->

Stores the geometry once and places instances. Use it from about a hundred copies.

```js
import { ball, cone, crowd, group, rod } from "livwerk"

const hill = ball("hill", { radius: [3, 0.7, 3], mat: { color: "#7e9a58", rough: 0.95 } }).center([0, 0, 0])
const tree = (k) => {
  const trunk = rod("trunk", { radius: 0.018, height: 0.12, mat: { color: "#5d4634" } })
  const crown = cone("crown", { radius: 0.1, height: 0.35 + 0.1 * k, mat: { color: k ? "#4c7d50" : "#3d6b4a" } }).on(trunk, { sink: 0.01 })
  return group("tree", [trunk, crown])
}
crowd("forest", tree, { vary: 2, count: 200, on: hill, gap: [0.05, 0.2], scale: [0.6, 1.3], turn: "any", slope: [0, 32], seed: 8 })
```

`on` covers a surface, `along` follows a line, `grid` fills a wall, an array of positions places copies exactly. `avoid` keeps clear of pieces or `{ path, width }`. Every rule: `help crowd`.
