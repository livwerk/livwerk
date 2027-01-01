# Shapes: outlines, profiles, paths, text

## Outlines

`plate` extrudes an outline drawn as seen from the front: `[x, y]`, where +x is the front's left. `slab` takes one drawn from above: `[x, z]`, +z toward the front. Both stay at the coordinates you drew until you place them, with `depth` centered on the drawing plane.

```js
import { plate, slab } from "livwerk"

const tray = slab("tray", {
  outline: [[-0.2, -0.1], [0.2, -0.1], { at: [0.2, 0.1], round: 0.04 }, { at: [-0.2, 0.1], round: 0.04 }],
  depth: 0.012,
  holes: [[[-0.05, -0.02], [0.05, -0.02], [0.05, 0.02], [-0.05, 0.02]]],
  mat: { color: "#b98a5a", rough: 0.5 },
})
plate("sign", { outline: [[-0.1, 0], [0.1, 0], [0.1, 0.08], [0, 0.12], [-0.1, 0.08]], depth: 0.01, mat: { color: "#2f5d50" } })
  .on(tray, { back: "60%" })
```

Write a corner as `{ at: [x, y], round }` to round it. Outlines close themselves and must not cross themselves.

## Turned profiles

`lathe` spins `[radius, height]` points around the vertical axis. `curve: true` smooths them; `{ radius, height, round }` rounds one point. Ends that do not reach the axis are capped flat.

For a hollow shape with an open bottom, go up the outside, down the inside, and repeat the first point. For a vessel, start and end on the axis.

```js
import { lathe } from "livwerk"

const vase = lathe("vase", { profile: [[0, 0], [0.04, 0], [0.065, 0.07], [0.03, 0.15], [0.04, 0.18], [0.036, 0.18], [0.026, 0.15], [0.06, 0.07], [0.036, 0.005], [0, 0.005]], curve: true })
  .look({ color: "#e9e2d3", rough: 0.3 })
lathe("shade", { profile: [[0.05, 0.1], [0.09, 0], [0.087, 0], [0.047, 0.1], [0.05, 0.1]] })
  .look({ color: "#2f5d50", rough: 0.6 }).beside(vase, "left", { gap: 0.03 })
```

## Paths

- `tube`: even pipe with flat ends. `sag` lets a two-point path hang; `curve: false` keeps corners; `loop: true` closes a path that has a `section`.
- `limb`: round ends, and `radius` may be a list from root to tip. Branches, fingers, tails.
- `ribbon`: flat, with `width` (a list tapers it), `thick`, and `up` or `side` for where its face points.

Path points can be coordinates, pieces or spots on pieces. Prefer spots: the path follows when the piece moves.

```js
import { limb, rod, tube } from "livwerk"

const wood = { color: "#4a3a2f", rough: 0.6 }
const a = rod("post", { radius: 0.012, height: 0.5, mat: wood }).at([-0.2, 0, 0])
const b = rod("post", { radius: 0.012, height: 0.4, mat: wood }).at([0.2, 0, 0])
tube("cable", { path: [a.along(0.95), b.along(0.95)], radius: 0.003, sag: 0.08, mat: { color: "#c8553d" } })
limb("branch", { path: [b.along(0.6), [0.3, 0.34, 0], [0.38, 0.42, 0.03]], radius: [0.01, 0.007, 0.003], mat: wood })
```

A `tube` with `section` sweeps an outline: see surfaces.

## Text and raw meshes

`words(name, { text, size, depth })` makes solid letters standing upright, `size` being the letter height. Place them with `.against(wall.front, { u: 0, v: 0.1 })`. `solid(name, { pos: [[x, y, z]…], tris: [[a, b, c]…] })` wraps a mesh you computed; list each triangle counterclockwise as seen from outside.

## Changing a piece

`.round(0.01, "top")` rounds only some edges (six sides, or `"upright"`). `.grow(1.2)` scales, `.mirror()` flips left and right, `.clone()` copies, `.lay("front")` tips a piece over before you place it. Noise roughens: `{ noise: { amount: 0.01, freq: 6, seed: 2 } }`.

Exact options: `livwerk help tube`. More: surfaces, booleans.
