<!-- boolean; combine shapes -->
# Booleans

```
a.union(b, { round })          a changes; b disappears unless keep: true
a.subtract(cutter, { chamfer })
a.intersect(b)
union("name", a, b, options)   as functions too
```

Options: `round` rounds the new edge (on a union, fills the corner), `chamfer` bevels it, `skin` is the look of cut faces, `blend` (union only) melts shapes together over that many meters.

## cut: holes, bores, bolt circles
<!-- make a hole; cut out; engrave; slot; drill -->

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

- Let cutters stick out past both surfaces; faces that line up exactly cause trouble.
- Place a cutter with `.at` or `.center`. `.on()` puts it outside the piece.
- Cut before grouping and before attaching anything.
- Cutters keep their names: `flange.hole("bolt hole#3")` has an axis, `radius` and `depth` for joints; `flange.inner("bolt hole#3").set({ radius: 0.01 })` resizes it.

## hollow: trays and boxes
<!-- hollow out; shell; box with thin walls; container -->

```js
import { box } from "livwerk"

const t = 0.006
const tray = box("tray", { size: [0.3, 0.08, 0.2], round: 0.01, mat: { color: "#b98a5a", rough: 0.5 } })
tray.subtract(box("cavity", { size: [0.3 - 2 * t, 0.2, 0.2 - 2 * t], round: 0.006 }).at([0, t, 0]), { round: 0.002 })
```

## fillet: round an existing edge
<!-- soften an inner corner -->

`body.fillet(0.006, [0.1, 0.2, 0.05])` rounds the edge nearest that point. Plain box or cylinder: `round` in its options, or `.round(0.006, "top")`.

## blend: melt shapes for creatures, clay, snow
<!-- melt shapes together; smooth union; clay -->

```js
import { ball, both, limb, look, union } from "livwerk"

const snow = look({ color: "#f1f4f6", rough: 0.85 })
const body = ball("body", { radius: 0.2 })
const head = ball("head", { radius: 0.12 }).on(body, { sink: 0.05 })
const arms = both((side, s) => limb("arm", { path: [[s * 0.15, 0.28, 0], [s * 0.24, 0.24, 0.05], [s * 0.27, 0.15, 0.1]], radius: [0.045, 0.04, 0.035] }))
union("figure", body, head, arms, { blend: 0.035, mat: snow })
```

- Add eyes, buttons and clothes afterwards as separate pieces.
- The originals still work as targets; aim at the round one: `eye.on(head.front.turn({ left: 30, up: 15 }), { sink: 0.004 })`.
- `cell` sets the grid size: smaller is finer and slower. Leave it out while shaping.
