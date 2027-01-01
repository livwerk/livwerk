# Booleans and fillets

`union`, `subtract` and `intersect` are methods, and also functions: `union("name", a, b, options)`. The method changes the piece it is called on. Cutters disappear unless you pass `keep: true`.

```js
import { around, cyl, look } from "livwerk"

const steel = look({ color: "#7f8c93", metal: 0.9, rough: 0.35 })
const flange = cyl("flange", { radius: 0.1, height: 0.02, mat: steel })
const neck = cyl("neck", { radius: 0.045, height: 0.08, mat: steel }).on(flange)
flange
  .union(neck, { round: 0.008 })
  .subtract(cyl("bore", { radius: 0.03, height: 0.2 }).at([0, -0.05, 0]), { chamfer: 0.003 })
  .subtract(around({ count: 6, radius: 0.075 }, (at) =>
    cyl("bolt hole", { radius: 0.008, height: 0.06 }).at([at.left, -0.02, at.front])), { chamfer: 0.0015 })
```

| Option | Effect |
| --- | --- |
| `round` | Rounds the new edge; on a union, fills the corner |
| `chamfer` | Bevels the new edge |
| `skin` | Look of the cut faces |
| `blend` | Union only: melts the shapes together over this many meters |

- Let cutters stick out past both surfaces. Faces that line up exactly cause trouble.
- Place the cutter with `.at` or `.center`. `.on()` would put it outside the piece.
- Cut before grouping, and before anything is attached to the piece.

Cutters keep their names: `flange.hole("bolt hole#3")` has an axis, `radius` and `depth` for joints, and `flange.inner("bolt hole#3").set({ radius: 0.01 })` resizes it.

## Hollow a box

```js
import { box } from "livwerk"

const t = 0.006
const tray = box("tray", { size: [0.3, 0.08, 0.2], round: 0.01, mat: { color: "#b98a5a", rough: 0.5 } })
tray.subtract(box("cavity", { size: [0.3 - 2 * t, 0.2, 0.2 - 2 * t], round: 0.006 }).at([0, t, 0]), { round: 0.002 })
```

## Fillet an existing edge

`body.fillet(0.006, [0.1, 0.2, 0.05])` rounds the edge nearest that point. For a plain box or cylinder use `round` in its options, or `.round(0.006, "top")`.

## Melt shapes together

For creatures, clay, snow and anything without hard joints:

```js
import { ball, both, limb, look, union } from "livwerk"

const snow = look({ color: "#f1f4f6", rough: 0.85 })
const body = ball("body", { radius: 0.2 })
const head = ball("head", { radius: 0.12 }).on(body, { sink: 0.05 })
const arms = both((side, s) => limb("arm", { path: [[s * 0.15, 0.28, 0], [s * 0.24, 0.24, 0.05], [s * 0.27, 0.15, 0.1]], radius: [0.045, 0.04, 0.035] }))
union("figure", body, head, arms, { blend: 0.035, mat: snow })
```

Add eyes, buttons and clothes as separate pieces afterwards. The originals still work as targets, so aim at the round one: `eye.on(head.front.turn({ left: 30, up: 15 }), { sink: 0.004 })`. `cell` sets the grid size; smaller is finer and slower, so leave it out while shaping.

More: joints uses holes as axes; export covers fusing for 3D printing.
