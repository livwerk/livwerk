<!-- start; livwerk; kit; api; first model; simple object; chair; table; stool; short film; example -->
# Livwerk

Models and films are JavaScript modules; each call adds a piece. This page is enough for a simple object and a short film. `chair.livwerk.js`:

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

```sh
livwerk run chair.livwerk.js --out out --var width=0.5
```

It prints every mistake with its line, then what floats, collides or leaves the picture. Fix, run again, and look at `out/sheet.png`: it cannot know what you meant. Code without `export` works too.

## Rules

- Meters, degrees, seconds. +y up, front faces +z, `left` is **+x** (viewer's left).
- Import every function. Name first, then options.
- `of`: what it is made of: `oak pine steel brass glass ceramic plastic rubber stone concrete foam jelly`… Your color: `of: { like: "plastic", color: "#c8553d" }`. Only a look: `mat: { color, rough, metal }`.
- Place pieces, then group them. `group(name, [pieces])` moves as one.
- `rand(n)` instead of `Math.random`.

## Shapes

```
box            size: [w, h, d]
ball           radius, or [rx, ry, rz]
cyl cone rod   radius, height, top
torus          radius, tube; lies flat
lathe          profile: [[radius, height], …], curve: true
plate          outline: [[x, y], …], depth; slab: from above
tube limb      path: [point, …], radius
words          text, size, depth
```

All take `round` for the edges.

## Place

```
a.on(b)  a.under(b)        b.front: outward from that side
a.against(b.front)         back flat on the face
a.beside(b, "left")        bottoms level
a.inside(b)  a.hang(b)     centers coincide; below b
a.at([x, y, z])            bottom center
a.center([x, y, z])        middle
```

Options: `left right front back up down` in meters or `"80%"` toward the edge; `gap sink spin lean`. In the air on purpose: `float: true`; overlapping: `through: true`.
Copies: `both((side) => …)`, `corners("80%", (at) => …)`, `around({ count, radius }, (at) => …)`, `row({ count, gap }, (at) => …)`; give `at` to the placing call.

## Film

`film.livwerk.js` reuses the chair and writes `out/film.mp4`:

```js
import { ball, box, film, go, release, shot } from "livwerk"
import chair from "./chair.livwerk.js"

const floor = box("floor", { size: [3, 0.05, 2], of: "concrete" }).at([0, -0.05, 0])
const near = chair(), far = chair({ width: 0.5 }).at([0.9, 0, -0.3])
const apple = ball("apple", { radius: 0.04, of: { like: "rubber", color: "#b3282d" } }).center([0, 1, 0], { float: true })
release(apple, { at: 0.5, push: { left: 0.4 } })
go(far, { at: 1, for: 1, to: { left: 0.4 } })
film({ size: [640, 360] })
shot(3, { look: [near, far], frame: "full", from: { left: 30, up: 15 }, to: { from: { left: 5 } } })
```

- `release`: it falls, bounces, can be hit. Hard pieces stay put until then; cloth and jelly move by themselves.
- `go`: you move it: `to spin lean hop path`. Contact can start things: `release(cup, { at: { hit: [ball, cup] } })`.
- `shot(seconds, view)`: one after another. `frame`: wide full medium close. Look at where things happen, or `follow: true`.

## Somebody else's model

`livwerk inspect x.livwerk.js --describe` lists its parameters, `livwerk ask x.livwerk.js list` its pieces. Change parameters first: `x({ width: 0.5 })`, `x.derive({ … })`. Copy its whole folder, not one file.

## More

Ask in your own words: `livwerk help make the ball bounce`, `livwerk help a waterfall`. All pages: `livwerk help topics`. Options of one function: `livwerk help lathe`.
