# Livwerk

A model is a JavaScript module; each shape call adds a piece. Save as `cup.livwerk.js`:

```js
import { box, cyl } from "livwerk"

const top = box("top", { size: [0.5, 0.03, 0.4], mat: { color: "#b98a5a" } })
cyl("cup", { radius: 0.035, height: 0.09, mat: { color: "#e9e2d3", rough: 0.3 } }).on(top, { left: "40%" })
```

## Rules

- Meters, degrees. +y up, front faces +z, `left` is **+x** (viewer's left).
- Import every function from `"livwerk"` in each file. It is built in, not installed.
- Every piece needs `mat`, its own or its group's: `color` "#rrggbb", `rough` 0 mirror to 1 chalk, `metal` 0 or 1.
- Place pieces before grouping; measuring a piece locks it. `group(name, [pieces], { mat })` moves as one.
- `rand(n)`, `sind`, `cosd`. No `Math.random`, `Date` or network.
- `params({ width: { value: 0.5, min: 0.3, max: 0.9 } })` makes a value adjustable; `--var width=0.8` sets it.
- `export default piece` puts only that piece in the scene.

## Shapes

`shape(name, { …, mat, round })`

```
box            size: [w, h, d]
ball           radius, or [rx, ry, rz]
cyl cone rod   radius, height, top
torus          radius, tube; lies flat
lathe          profile: [[radius, height], …], curve
plate          outline: [[x, y], …], depth; slab: from above
tube limb      path: [point, …], radius
words          text, size, depth
```

## Place by relation

```
a.on(b)  a.under(b)        b.front: outward from that side
a.against(b.front)         back flat on the face
a.beside(b, "left")        bottoms level
a.inside(b)                centers coincide
a.hang(b, { gap })         below b
a.at([x, y, z])            bottom center
a.center([x, y, z])        middle
```

Options: `left right front back up down` in meters or `"80%"` toward the edge; `gap sink spin`, `lean: { left: 10 }`.
Copies: `both corners around row` (help repetition).

## Build and check

```sh
livwerk run cup.livwerk.js --out out  # model.glb, sheet.png
livwerk ask cup.livwerk.js            # issues as JSON
```

After each change: run, fix, look at `out/sheet.png`. Intended gap: `float: true`; overlap: `through: true`.

Next: `livwerk help topics`, `help guide example` (parameters, groups), `help lathe .on` (signatures).
