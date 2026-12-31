---
title: Repetition
description: Pairs, corners, rings, rows, scatter and crowds.
section: advanced
order: 3
---

| Function | Calls you back for |
| --- | --- |
| `both((side, s) => …)` | Left and right. `s` is 1 on the left, -1 on the right |
| `corners("86%", (at, i) => …)` | Four corners |
| `around({ count, radius }, (at, i, deg) => …)` | A circle, facing outward |
| `row({ count, gap }, (at, i) => …)` | A line. `gap` is center to center |
| `scatter({ count, seed }, (at, i) => …)` | Random spots that do not overlap |

Pass `at` straight to `.on()` or `.under()`. To add options, spread it: `.on(cake, { ...at, sink: 0.004 })`.

```js livwerk
import { around, ball, box, cyl, rand, scatter } from "livwerk"

const cake = cyl("cake", { radius: 0.12, height: 0.07, round: 0.012 }).look({ color: "#f3e6d3", rough: 0.6 })
const top = cyl("tier", { radius: 0.075, height: 0.055, round: 0.01 }).look({ color: "#e7a7a4", rough: 0.6 }).on(cake)
around({ count: 18, radius: "84%" }, (at) => ball("cherry", { radius: 0.011 }).look({ color: "#8e1f2c", rough: 0.2, coat: 1 }).on(cake, at))
around({ count: 7, radius: "68%" }, (at) => {
  const stick = cyl("candle", { radius: 0.0035, height: 0.045 }).look({ color: "#5b8e7d", rough: 0.5 }).on(top, at)
  ball("flame", { radius: [0.003, 0.007, 0.003] }).look({ color: "#ffd08a", glow: { color: "#ffb347", power: 3 } }).on(stick)
})
scatter({ count: 20, seed: 5, radius: "45%" }, (at) =>
  box("sprinkle", { size: [0.008, 0.002, 0.002] }).look({ color: ["#c8553d", "#2f6690", "#e8b04b"][Math.floor(rand(at.spin) * 3)] }).on(top, at))
```

![A two-tier cake with cherries, candles and sprinkles](/docs/repetition-1.webp)

## Between two paths

`row` can connect two lines, such as spindles between a seat and a rail:

```js livwerk
import { box, look, row, tube } from "livwerk"

const mat = look({ color: "#8a5f3a", rough: 0.5 })
const rail = tube("rail", { path: [[-0.3, 0.32, 0], [0, 0.4, 0], [0.3, 0.32, 0]], radius: 0.014, mat })
const sill = box("sill", { size: [0.66, 0.03, 0.05], mat })
row({ count: 11, between: [[sill.top.slide({ right: 0.28 }), sill.top.slide({ left: 0.28 })], rail] }, (from, i, to) =>
  tube("spindle", { path: [from, to], radius: 0.006, mat }))
```

![A balustrade whose spindles meet a curved rail at different heights](/docs/repetition-2.webp)

The spindles reach the rail wherever it is. No height has to be calculated.

## Thousands of copies

`crowd` places instances. The geometry is stored once, which keeps files small.

```js livwerk
import { ball, cone, crowd, group, rod } from "livwerk"

const hill = ball("hill", { radius: [3, 0.7, 3], noise: { amount: 0.12, freq: 0.7, seed: 3 } }).look({ color: "#7e9a58", rough: 0.95 }).center([0, 0, 0])
const path = [[-2.6, 0.6], [-0.8, -0.2], [0.9, 0.3], [2.6, -0.5]]
const tree = (k) => {
  const trunk = rod("trunk", { radius: 0.018, height: 0.12 }).look({ color: "#5d4634", rough: 0.9 })
  const crown = cone("crown", { radius: 0.09 + 0.02 * k, height: 0.34 + 0.06 * k }).look({ color: ["#3d6b4a", "#4c7d50", "#5f8a4c"][k], rough: 0.9 }).on(trunk, { sink: 0.01 })
  return group("tree", [trunk, crown])
}
crowd("forest", tree, { vary: 3, count: 320, on: hill, gap: [0.05, 0.2], scale: [0.6, 1.3], turn: "any", slope: [0, 32], avoid: [{ path, width: 0.5 }], seed: 8 })
```

![A green hill covered in small trees, with a clear path through them](/docs/repetition-3.webp)

`on` is the surface to cover, `gap` the free space between copies, `avoid` what to stay clear of. Other rules place copies `along` a line, on a `grid`, at an explicit list of positions, or by a density `map`. Give `eye` a point and distant copies use fewer triangles.
