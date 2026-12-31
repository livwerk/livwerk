---
title: Surfaces
description: Lofts, sheets, panels, bending and wrapping.
section: advanced
order: 2
---

## Loft

A loft connects cross-sections. Each one has a position and an outline, or just a radius.

```js livwerk
import { cosd, loft, sind } from "livwerk"

const wave = (r, depth) => Array.from({ length: 72 }, (_, i) => {
  const k = r * (1 + depth * cosd(i * 5 * 6))
  return [k * cosd(i * 5), k * sind(i * 5)]
})
loft("twist", { sections: [
  { at: [0, 0, 0], section: wave(0.05, 0) },
  { at: [0, 0.07, 0], section: wave(0.085, 0.05), turn: 15 },
  { at: [0, 0.17, 0], section: wave(0.055, 0.09), turn: 45 },
  { at: [0, 0.25, 0], section: wave(0.075, 0.12), turn: 70 },
], curve: true, up: [0, 0, 1] }).look({ color: "#3f7f8c", rough: 0.25, coat: 0.6 })
```

![A twisted, fluted teal form that swells near the bottom](/docs/surfaces-1.webp)

`turn` rotates a section. `point: true` ends the loft in a tip. `curve: true` makes the shape flow smoothly from one section to the next.

## Sweep

A `tube` with a `section` sweeps an outline along a path: moldings, frames, rails. `loop: true` closes the path. `scale`, `twist` and `to` change the section along the way.

```js livwerk
import { plate, tube } from "livwerk"

const profile = [[0, 0], [0.05, 0], [0.05, 0.012], [0.034, 0.02], [0.03, 0.034], [0, 0.034]]
tube("frame", { path: [[-0.2, 0.05, 0], [0.2, 0.05, 0], [0.2, 0.55, 0], [-0.2, 0.55, 0]], section: profile, loop: true, curve: false, up: [0, 0, 1] })
  .look({ color: "#c79a55", metal: 0.8, rough: 0.35 })
plate("canvas", { outline: [[-0.2, 0.05], [0.2, 0.05], [0.2, 0.55], [-0.2, 0.55]], depth: 0.006, round: 0 })
  .shift({ back: 0.0035 })
  .look({ color: "#e8ddc7", rough: 0.9, on: [{ noise: 160, color: "#5b8e7d", mix: 0.8 }, { noise: 70, color: "#c8553d", mix: 0.5, amount: 0.3 }] })
```

![A gilded picture frame around an abstract canvas](/docs/surfaces-2.webp)

## Bend, twist, taper, wrap

These work on finished pieces. Values are totals over the whole length.

```js
blade.twist(35)
post.taper(0.6)
sign.bend({ front: 35 })
label.wrap(bottle, { at: bottle.front })
```

`wrap` lays something flat onto something curved and keeps its size, so text on a label is not stretched.

## Contours

`scene.contour(points)` makes a closed outline you can offset, round and walk along:

```js livwerk
import { box, cosd, loft, look, row, scene } from "livwerk"

const oak = look({ color: "#c08a55", rough: 0.5 })
const outline = scene.contour([[-0.18, 0.012, 0.11], [0.18, 0.012, 0.11], [0.18, 0.012, -0.11], [-0.18, 0.012, -0.11]]).round(0.07)
loft("tray", { sections: [0, 0.012].map((y) => ({ at: [0, y, 0], facing: outline.normal, section: outline.points.map(([x, , z]) => [x, -z]) })), up: [0, 0, -1], caps: true, curve: false, mat: oak })
row({ along: outline.offset(-0.012), count: 44, face: "out" }, (at, i) =>
  box("slat", { size: [0.013, 0.036 + 0.014 * cosd(i * 360 / 11), 0.005], round: 0.002, mat: { color: i % 11 ? "#7a4a30" : "#d3a55b", rough: 0.45 } }).on(at, { sink: 0 }))
```

![An oval tray with a fence of small slats around its edge](/docs/surfaces-3.webp)

## Free-form sheets

`sheet` builds a surface from rows of control points, or from measured lines with `fit`. `fill` closes the gap between two to four edges and can match their curvature. `panel` cuts a panel out of a base surface with a gap, a thickness and a folded rim, which is how car doors and hoods are made. `dent` presses a hollow into a surface before you panel it.

Check the result with `livwerk inspect --show zebra`. Stripes should run across a seam without a kink. `scene.seam(a.edge("front"), b.edge("back"))` gives the gap in millimeters and the angle in degrees.
