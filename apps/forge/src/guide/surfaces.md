# Surfaces

## Loft: connect cross-sections

```js
import { cosd, loft, sind } from "livwerk"

const wave = (r, depth) => Array.from({ length: 72 }, (_, i) => {
  const k = r * (1 + depth * cosd(i * 30))
  return [k * cosd(i * 5), k * sind(i * 5)]
})
loft("vase", { sections: [
  { at: [0, 0, 0], section: wave(0.05, 0) },
  { at: [0, 0.07, 0], section: wave(0.085, 0.05), turn: 15 },
  { at: [0, 0.17, 0], section: wave(0.055, 0.09), turn: 45 },
  { at: [0, 0.25, 0], section: wave(0.075, 0.12), turn: 70 },
], curve: true, up: [0, 0, 1] }).look({ color: "#3f7f8c", rough: 0.25, coat: 0.6 })
```

A section is an outline or a radius. Use the same number of points in each. `point: true` ends in a tip. Sections may travel sideways too: `at` can follow any path.

## Sweep: one outline along a path

```js
import { tube } from "livwerk"

tube("frame", {
  path: [[-0.2, 0.05, 0], [0.2, 0.05, 0], [0.2, 0.55, 0], [-0.2, 0.55, 0]],
  section: [[0, 0], [0.05, 0], [0.05, 0.012], [0.03, 0.034], [0, 0.034]],
  loop: true, curve: false, up: [0, 0, 1],
}).look({ color: "#c79a55", metal: 0.8, rough: 0.35 })
```

Without `curve: false` the corners become a smooth curve. `scale`, `twist` and `to` change the section along the way.

## Surface: a function of u and v

```js
import { sind, surface } from "livwerk"

surface("sail", { fn: (u, v) => [u - 0.5, v, 0.15 * sind(180 * u) * sind(180 * v)], u: 48, v: 48, thick: 0.004 })
  .look({ color: "#e8ddc7", rough: 0.8 })
```

`u` and `v` run from 0 to 1. Use `closeU: true` for a tube-like surface.

## Bend finished pieces

```js
import { box, cyl, words } from "livwerk"

const jar = cyl("jar", { radius: 0.05, height: 0.14, mat: { color: "#dfe7e4", rough: 0.15 } })
box("label", { size: [0.09, 0.05, 0.001], round: 0, mat: { color: "#f3e6d3", rough: 0.9 } }).wrap(jar, { at: jar.front })
box("blade", { size: [0.03, 0.3, 0.006], mat: { color: "#9aa4aa", metal: 1, rough: 0.3 } }).twist(60).taper(0.5).beside(jar, "left", { gap: 0.03 })
```

`.bend({ front: 35 })`, `.twist(60)` and `.taper(0.5)` are totals over the whole length. `.wrap` lays something flat onto something curved and keeps its size.

## Free-form

- `sheet(name, { lines: rows of points, thick })` is a smooth skin over control points.
- `fill(name, { edges: [a.edge("front"), b.edge("back")], smooth: 1 })` closes the gap between two to four edges.
- `panel` cuts a panel with a gap and folded rim out of a base surface, like a car door.
- `scene.contour(points)` makes a closed outline with `.offset(d)`, `.round(r)` and `row({ along: contour, count }, …)`.

Read `livwerk help sheet panel fill` before using these. To judge smoothness: `livwerk inspect model.livwerk.js --show zebra --out zebra.png`; stripes should cross a seam without a kink.
