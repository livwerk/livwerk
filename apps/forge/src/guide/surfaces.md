<!-- kit curvy; curvy; curved surface -->
# Surfaces

```
loft      cross-sections joined into a skin
tube      with section: one outline swept along a path
surface   a function of u and v
.bend .twist .taper .wrap   deform finished pieces
sheet     smooth skin over control points
fill      closes the gap between two to four edges
panel     panel with a gap and folded rim, cut from a base surface
```

## loft: connect cross-sections
<!-- shape through several sections; hull; nose of a plane; car body -->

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

A section is an outline or a radius, the same number of points in each. `at` may follow any path. `point: true` ends in a tip.

## sweep: one outline along a path, frames
<!-- moulding; picture frame; same profile along a path -->

```js
import { tube } from "livwerk"

tube("frame", {
  path: [[-0.2, 0.05, 0], [0.2, 0.05, 0], [0.2, 0.55, 0], [-0.2, 0.55, 0]],
  section: [[0, 0], [0.05, 0], [0.05, 0.012], [0.03, 0.034], [0, 0.034]],
  loop: true, curve: false, up: [0, 0, 1],
}).look({ color: "#c79a55", metal: 0.8, rough: 0.35 })
```

`curve: false` keeps corners. `scale`, `twist` and `to` change the section along the way.

## surface: a function of u and v
<!-- wavy sheet; surface from a formula -->

```js
import { sind, surface } from "livwerk"

surface("sail", { fn: (u, v) => [u - 0.5, v, 0.15 * sind(180 * u) * sind(180 * v)], u: 48, v: 48, thick: 0.004 })
  .look({ color: "#e8ddc7", rough: 0.8 })
```

`u`, `v`: 0 to 1. `closeU: true` for a tube-like surface.

## bend: bend, twist, taper, wrap finished pieces
<!-- bend; twist; wrap around -->

```js
import { box, cyl, words } from "livwerk"

const jar = cyl("jar", { radius: 0.05, height: 0.14, mat: { color: "#dfe7e4", rough: 0.15 } })
box("label", { size: [0.09, 0.05, 0.001], round: 0, mat: { color: "#f3e6d3", rough: 0.9 } }).wrap(jar, { at: jar.front })
box("blade", { size: [0.03, 0.3, 0.006], mat: { color: "#9aa4aa", metal: 1, rough: 0.3 } }).twist(60).taper(0.5).beside(jar, "left", { gap: 0.03 })
```

`.bend({ front: 35 })`, `.twist(60)`, `.taper(0.5)` are totals over the whole length. `.wrap` lays a flat piece onto a curved one and keeps its size.

## free: sheet, fill, panel, contour
<!-- patch between curves -->

```
sheet(name, { lines: rows of points, thick })
fill(name, { edges: [a.edge("front"), b.edge("back")], smooth: 1 })
panel(name, { base, inside, gap, hem })    like a car door
scene.contour(points)    closed outline: .offset(d), .round(r), row({ along: contour, count }, …)
```

First read `livwerk help sheet panel fill`. Judge smoothness with `livwerk inspect model.livwerk.js --show zebra --out zebra.png`: stripes cross a good seam without a kink.
