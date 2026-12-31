---
title: Booleans and fillets
description: Cut holes, merge shapes, round the joins, and melt forms together.
section: advanced
order: 1
---

```js livwerk
import { around, cyl, look } from "livwerk"

const steel = look({ color: "#7f8c93", metal: 0.9, rough: 0.35 })
const flange = cyl("flange", { radius: 0.1, height: 0.02, mat: steel })
const neck = cyl("neck", { radius: 0.045, height: 0.08, mat: steel }).on(flange)
flange
  .union(neck, { round: 0.008 })
  .subtract(cyl("bore", { radius: 0.03, height: 0.2 }).at([0, -0.05, 0]), { chamfer: 0.003 })
  .subtract(around({ count: 6, radius: 0.075 }, (at) => cyl("bolt hole", { radius: 0.008, height: 0.06 }).at([at.left, -0.02, at.front])),
    { chamfer: 0.0015, skin: { color: "#d3a55b", metal: 1, rough: 0.3 } })
```

![A steel flange with a central bore and six brass-lined bolt holes](/docs/booleans-1.webp)

`union`, `subtract` and `intersect` are methods and also functions: `union("name", a, b)`. Results are closed solids. Cutters disappear unless you pass `keep: true`.

The last argument finishes the cut:

| Key | Effect |
| --- | --- |
| `round` | Rounds the new edge. On a union it fills the corner with a fillet |
| `chamfer` | Bevels the new edge |
| `skin` | Material for the cut faces |
| `blend` | Union only: melts the shapes together, in meters |

Make cutters longer than the thing they cut. Faces that line up exactly are the usual cause of trouble.

## Reuse the hole

A cutter leaves its name behind. `flange.hole("bolt hole#3")` gives you its axis, radius and depth, ready for `assemble`. To resize a hole later, use `flange.inner("bolt hole#3").set({ radius: 0.01 })`, before anything is attached to it. `flange.tree()` prints every step that made the piece.

## Fillet existing edges

```js
body.fillet(0.006, [0.1, 0.2, 0.05])
body.fillet([0.003, 0.012, 0.003], [0.1, 0.2, 0.05])
```

The point only has to be near the edge you mean. A list of radii varies along the edge. For a plain box or cylinder, the `round` option on the shape is simpler.

## Melt shapes together

```js livwerk
import { ball, both, limb, look, union } from "livwerk"

const snow = look({ color: "#f1f4f6", rough: 0.85 })
const body = ball("body", { radius: 0.2 }).look(snow)
const chest = ball("chest", { radius: 0.15 }).on(body, { sink: 0.06 })
const head = ball("head", { radius: 0.11 }).on(chest, { sink: 0.04 })
const arms = both((side, s) => limb("arm", { path: [[s * 0.11, 0.42, 0], [s * 0.2, 0.36, 0.05], [s * 0.23, 0.27, 0.1]], radius: [0.045, 0.04, 0.035] }))
union("figure", body, chest, head, arms, { blend: 0.035, mat: snow })
```

![A smooth white figure whose body, chest, head and arms flow into one another](/docs/booleans-2.webp)

`blend: 0.035` rounds every meeting line over about 35 mm. It is the quickest way to creatures, snow, clay and anything else without hard joints. Add faces, buttons and clothes as separate pieces on top.

Blending rebuilds the surface on a grid. `cell` sets the grid size, and small cells take longer. Leave it out while you are working.
