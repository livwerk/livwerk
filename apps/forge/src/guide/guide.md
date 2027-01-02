<!-- start; livwerk; kit; api; first model; simple object; chair; table; stool; short film; example -->
# Livwerk

Each call adds a piece. `chair.livwerk.js`:

```js
import { box, corners, cyl, group } from "livwerk"

export const part = { params: { width: { value: 0.42, min: 0.35, max: 0.6 } } }

export default ({ width }) => {
  const seat = box("seat", { size: [width, 0.03, 0.42], of: "oak" }).at([0, 0.45, 0])
  const legs = corners("80%", (at) => cyl("leg", { radius: 0.018, height: 0.45, of: "oak" }).under(seat, at))
  const back = box("back", { size: [width, 0.42, 0.02], of: "oak" }).on(seat, { back: "95%", lean: { back: 8 } })
  return group("chair", [seat, legs, back])
}
```

`livwerk run chair.livwerk.js --out out --var width=0.5` prints misspelled names with their lines, then what floats or collides. Run after each change and look at `out/sheet.png`. `export` is optional.

## Rules

- Meters, degrees, seconds. +y up, front faces +z, `left` is **+x** (viewer's left).
- Import every function. Name first, then options.
- `of`, the material: `oak pine steel brass glass ceramic plastic rubber concrete linen silk paper`… Colored: `of: { like: "plastic", color: "#c8553d" }`. Looks only: `mat: { color, rough, metal, glow }`.
- Place pieces, then group them. `rand(n)` replaces `Math.random`.

## Shapes

```
box            size: [w, h, d], round: edge radius
ball           radius, or [rx, ry, rz]
cyl cone rod   radius, height, top
lathe          profile: [[radius, height], …]; hollow: end on the first point
plate          outline: [[x, y], …], depth; slab: from above
tube limb      path: [point, …], radius
words          text, size, depth
```

## Place

```
a.on(b)  a.under(b)        b.front: outward from that side
a.against(b.front)         back flat on the face
a.beside(b, "left")        bottoms level
a.inside(b)  a.hang(b)     centers coincide; below b
a.at([x, y, z])            bottom center
a.center([x, y, z])        middle
```

Options: `left right front back up down` in meters or `"80%"` toward the edge; `gap sink spin`; `lean: { right: 20 }`, the top goes right. Meant to hover: `float: true`; to overlap: `through: true`.
Copies: `both((side) => …)`, `corners("80%", (at) => …)`, `around({ count, radius }, (at) => …)`, `row({ count, gap }, (at) => …)`.

## Light and pictures

```js
import { ball, cyl, lathe, render } from "livwerk"
import chair from "./chair.livwerk.js"

chair()
const pole = cyl("pole", { radius: 0.008, height: 0.3, of: "brass" }).at([0, 0.48, 0])
const bulb = ball("bulb", { radius: 0.03, mat: { color: "#ffd9a0", glow: 30 } }).on(pole)
lathe("shade", { profile: [[0.14, 0], [0.09, 0.18], [0.088, 0.18], [0.138, 0], [0.14, 0]], of: "linen" }).at([0, 0.73, 0], { float: true })
render("cinematic", { look: bulb, frame: 0.1, light: 0.15, size: [1280, 960] })
```

`glow` lights what is near, cloth lets it through; `light` dims the rest. Evening: `sky: air({ sun: { left: 60, up: 6 } })` in `render` or `shot`.

## Film

```js
import { ball, box, cyl, film, release, shot } from "livwerk"
import chair from "./chair.livwerk.js"

box("floor", { size: [3, 0.05, 2], of: "concrete" }).at([0, -0.05, 0])
chair().at([0, 0, -0.4])
const can = cyl("can", { radius: 0.03, height: 0.14, of: "plastic" }).at([0.4, 0, 0.2])
const rolling = ball("ball", { radius: 0.06, of: "rubber" }).at([-0.5, 0, 0.2])
release(can)
release(rolling, { at: 0.5, push: { left: 2 } })
film({ size: [640, 360] })
shot(3, { look: [can, rolling], frame: "full", from: { left: 30, up: 15 } })
```

- `release` lets a hard piece fall, bounce and be hit. Until then it is a fixed obstacle: release what should tip over from the start.
- `go(piece, { at: 1, for: 2, to: { left: 0.4 }, spin: 90 })` moves it by hand.
- `frame`: wide full medium close; `to` moves the camera, `follow: true` stays with `look`. Shots follow one another.

## More

Ask in your own words, `livwerk help a waterfall`, or by function, `livwerk help lathe`. Copying a model takes its whole folder.
