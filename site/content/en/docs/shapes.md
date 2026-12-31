---
title: Shapes
description: Boxes, turned profiles, tubes, limbs and outlines.
section: core
order: 1
---

Give the shape a name, then pass its dimensions and options in one object. Sizes are meters. Up is +y and the front faces +z.

```js livwerk
import { ball, box, cone, cosd, cyl, lathe, plate, sind, torus } from "livwerk"

const palette = ["#c8553d", "#d99a4e", "#5b8e7d", "#2f6690", "#7a5c86", "#8d6a4f", "#4f7f52", "#b8475a"]
const paint = (i) => ({ color: palette[i], rough: 0.45 })
const x = (i) => 0.525 - i * 0.15

box("box", { size: [0.1, 0.1, 0.1], round: 0.01 }).look(paint(0)).at([x(0), 0, 0])
cyl("cylinder", { radius: 0.05, height: 0.1 }).look(paint(1)).at([x(1), 0, 0])
cyl("prism", { radius: 0.055, height: 0.1, segs: 6 }).look(paint(2)).at([x(2), 0, 0])
cone("cone", { radius: 0.055, height: 0.12 }).look(paint(3)).at([x(3), 0, 0])
ball("ball", { radius: 0.055 }).look(paint(4)).at([x(4), 0, 0])
torus("ring", { radius: 0.042, tube: 0.014 }).look(paint(5)).at([x(5), 0, 0])
lathe("vase", { profile: [
  { radius: 0, height: 0 }, { radius: 0.035, height: 0 }, { radius: 0.055, height: 0.05 },
  { radius: 0.022, height: 0.11 }, { radius: 0.032, height: 0.14 }, { radius: 0, height: 0.14 },
], curve: true }).look(paint(6)).at([x(7), 0, 0])
plate("star", { outline: Array.from({ length: 10 }, (_, i) => {
  const r = i % 2 ? 0.026 : 0.058
  return [r * sind(i * 36), 0.0469 + r * cosd(i * 36)]
}), depth: 0.025, round: 0 }).look(paint(7)).at([x(6), 0, 0])
```

![Eight basic shapes in a row, each in its own color](/docs/shapes-1.webp)

## Solids

| Call | Notes |
| --- | --- |
| `ball(name, { radius })` | Pass `[rx, ry, rz]` for an ellipsoid |
| `box(name, { size: [w, h, d] })` | `round: 0` for razor edges |
| `cyl(name, { radius, height })` | `top` is the upper radius, `segs: 6` makes a hexagon |
| `cone(name, { radius, height })` | |
| `rod(name, { radius, height, top })` | A cylinder for legs and posts |
| `torus(name, { radius, tube })` | Lies flat |

Edges are slightly rounded by default because real edges are. Set `round` in meters, or call `.round(0.01, "top")` to round only some of them. Named groups of edges are the six sides plus `"upright"` for the vertical ones.

## Outlines

`plate` takes an outline as seen from the front, `slab` as seen from above. Both take a `depth` and a list of `holes`.

```js
import { slab } from "livwerk"

slab("tray", { outline: [[-0.2, -0.1], [0.2, -0.1], { at: [0.2, 0.1], round: 0.04 }, { at: [-0.2, 0.1], round: 0.04 }], depth: 0.012 })
```

To round one corner, write that point as `{ at: [x, y], round }`.

`lathe` spins a profile. Ends that do not reach the axis are closed off flat. For something hollow, like a lampshade, go up the outside, come down the inside, and repeat the first point at the end.

## Along a path

```js livwerk
import { limb, ribbon, rod, tube } from "livwerk"

const post = rod("post", { radius: 0.012, height: 0.5, mat: { color: "#4a3a2f", rough: 0.6 } })
limb("branch", { path: [post.along(0.7), [0.12, 0.42, 0], [0.24, 0.5, 0.02]], radius: [0.011, 0.008, 0.003] })
  .look({ color: "#4a3a2f", rough: 0.6 })
tube("cord", { path: [post.tip, [-0.15, 0.49, 0], [-0.3, 0.5, 0]], radius: 0.004, sag: 0.05 })
  .look({ color: "#c8553d", rough: 0.7 })
ribbon("banner", { path: [[-0.3, 0.5, 0], [-0.3, 0.36, 0.03], [-0.3, 0.22, 0]], width: [0.09, 0.09, 0.05], thick: 0.002, side: [1, 0, 0] })
  .look({ color: "#d99a4e", rough: 0.8 })
```

![A post with a tapering branch, a sagging cord and a hanging ribbon](/docs/shapes-2.webp)

- `tube` is a pipe with flat ends. `sag` lets the middle hang. `curve: false` gives straight segments. `section` sweeps an outline instead of a circle.
- `limb` has round ends and changes thickness: branches, fingers, tails.
- `ribbon` is flat. `up` says which way its face points; use `side` when it loops.

Path points can be coordinates, pieces, or places on pieces such as `post.tip` and `post.along(0.7)`. Prefer those. When the post moves, the branch stays attached. Add `over: piece` and the path drapes across that piece's surface.

## Text and your own meshes

`words("sign", { text: "OPEN", size: 0.1, depth: 0.01 })` makes 3D text. `solid(name, { pos, tris })` wraps a mesh you computed. It behaves like any other piece from then on.

For lofts, sheets and panels, see [Surfaces](/docs/surfaces).
