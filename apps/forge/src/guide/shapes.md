<!-- kit shapes; basic shapes; cube; sphere; cylinder; which shapes are there -->
# Shapes

```
plate   [x, y] outline seen from the front, depth along z
slab    [x, z] outline seen from above, depth along y
lathe   [radius, height] profile spun around the vertical axis
tube    flat ends, even radius, or any section
limb    round ends, radius may vary along the path
ribbon  flat strip: width, thick
words   solid letters
solid   your own triangles
```

All take `mat round segs noise`.

## outline: flat outlines, rounded corners, holes
<!-- flat shape; rounded rectangle; board with holes; sign; star -->

- `plate`: +x is the front's left. `slab`: +z is toward the front. `depth` is centered on the drawing plane.
- Coordinates stay as drawn until you place the piece.
- `{ at: [x, y], round }` rounds a corner. Outlines close themselves and must not cross themselves.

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

## lathe: turned and hollow profiles
<!-- vase; bottle; bowl; cup; wine glass; turned leg; lampshade -->

- `curve: true` smooths the profile; `{ radius, height, round }` rounds one point.
- Vessel: start and end on the axis.
- Hollow with an open bottom: up the outside, down the inside, repeat the first point.
- Ends off the axis are capped flat.

```js
import { lathe } from "livwerk"

const vase = lathe("vase", { profile: [[0, 0], [0.04, 0], [0.065, 0.07], [0.03, 0.15], [0.04, 0.18], [0.036, 0.18], [0.026, 0.15], [0.06, 0.07], [0.036, 0.005], [0, 0.005]], curve: true })
  .look({ color: "#e9e2d3", rough: 0.3 })
lathe("shade", { profile: [[0.05, 0.1], [0.09, 0], [0.087, 0], [0.047, 0.1], [0.05, 0.1]] })
  .look({ color: "#2f5d50", rough: 0.6 }).beside(vase, "left", { gap: 0.03 })
```

## path: pipes, cables, branches, ribbons
<!-- pipe; cable; wire; branch; handle; noodle; bar between two legs; join two pieces with a bar; stretcher; crossbar -->

```
tube    sag: hang a two-point path. curve: false keeps corners. loop: true closes a path with a section
limb    radius: [root, …, tip]. Branches, fingers, tails
ribbon  width (a list tapers it), thick, up or side: where its face points
```

Path points: coordinates, pieces or spots on pieces. Prefer spots; the path follows when the piece moves.

```js
import { limb, rod, tube } from "livwerk"

const wood = { color: "#4a3a2f", rough: 0.6 }
const a = rod("post", { radius: 0.012, height: 0.5, mat: wood }).at([-0.2, 0, 0])
const b = rod("post", { radius: 0.012, height: 0.4, mat: wood }).at([0.2, 0, 0])
tube("cable", { path: [a.along(0.95), b.along(0.95)], radius: 0.003, sag: 0.08, mat: { color: "#c8553d" } })
limb("branch", { path: [b.along(0.6), [0.3, 0.34, 0], [0.38, 0.42, 0.03]], radius: [0.01, 0.007, 0.003], mat: wood })
```

Sweep an outline: `help surfaces sweep`.

## text: solid letters and raw meshes
<!-- letters; write a word; logo; raw mesh; own triangles -->

- `words(name, { text, size, depth })` stands upright; `size` is the letter height. Place with `.against(wall.front, { u: 0, v: 0.1 })`.
- `solid(name, { pos: [[x, y, z]…], tris: [[a, b, c]…] })`: triangles counterclockwise seen from outside.

## edit: round, scale, mirror, copy a piece
<!-- round the edges; bevel; scale; bigger; smaller; mirror; copy a piece; rotate; lay it down -->

```
.round(0.01, "top")   only these edges: six sides or "upright"
.grow(1.2)            scale
.mirror()             swap left and right
.clone()              copy
.lay("front")         tip over; call before placing
noise: { amount: 0.01, freq: 6, seed: 2 }   roughen (option)
```
