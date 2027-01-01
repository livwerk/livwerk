---
name: livwerk
description: Creates and edits parametric 3D models written as JavaScript with Livwerk, then builds them with the livwerk command line into GLB, STL, 3MF or OBJ. Use when the user wants a 3D model, prop, product, furniture, mechanism, building or 3D-printable part generated from code, when files end in .livwerk.js or import from "livwerk", or when such a model needs to be checked, rendered, varied, remixed or exported.
license: MIT
---

# Livwerk

A model is a JavaScript module; each shape call adds a piece. Save as `table.livwerk.js`:

```js
import { ball, box, corners, cyl, group, look, params } from "livwerk"

const { width, paint } = params({
  width: { value: 0.5, min: 0.35, max: 0.9 },
  paint: { value: "#2f5d50" },
})
const oak = look({ color: "#b98a5a", rough: 0.55 })

const top = box("top", { size: [width, 0.03, 0.4] }).at([0, 0.45, 0])
const legs = corners("84%", (at) => cyl("leg", { radius: 0.013, top: 0.019, height: 0.45 }).under(top, at))
const drawer = box("drawer", { size: [width / 2, 0.08, 0.35] }).look({ color: paint, rough: 0.4 }).under(top)
const knob = ball("knob", { radius: 0.012 }).on(drawer.front)
group("table", [top, legs, drawer, knob], { mat: oak })

cyl("cup", { radius: 0.035, height: 0.09 }).look({ color: "#e9e2d3" }).on(top, { left: "40%" })
```

## Rules

- Import every function you use, in every file. `"livwerk"` is built in, not installed.
- Meters and degrees. +y is up, the front faces +z, `left` is **+x** (viewer's left).
- Colors are `"#rrggbb"`. `rough`: 0 mirror, 1 chalk; `metal`: 0 or 1. Every piece needs a look, its own or its group's `mat`.
- No `Math.random`, `Date` or network. Use `rand(n)`, and `sind`/`cosd` for degrees.
- With `export default piece`, only that piece enters the scene.

## Shapes

`shape(name, options)`, plus `mat` and `round`:
`box {size: [w, h, d]}`, `ball {radius}` (or `[rx, ry, rz]`), `cyl`/`cone`/`rod {radius, height, top}`, `torus {radius, tube}` (lies flat), `lathe {profile: [[radius, height]…], curve}`, `plate {outline: [[x, y]…], depth}` (drawn from the front; `slab` from above), `tube`/`limb {path: [point…], radius}`, `words {text, size, depth}`.

## Place by relation

Say what touches what instead of computing coordinates, so the model survives parameter changes.

- `.on(x)`, `.under(x)`, `.against(x.front)`, `.beside(x, "left", { gap })`, `.hang(x, { gap })`, `.inside(x)`.
- `.at([x, y, z])` sets the bottom center, `.center([x, y, z])` the middle.
- Options: `left right front back` offset from the center, in meters or `"80%"` toward the edge; `spin`, `lean: { left: 10 }`, `sink`, `gap`.
- Targets can be sides: `x.front`, `x.top`; on round pieces `x.front.turn({ left: 20, up: 10 })`. Long pieces have `.tip`, `.root`, `.along(0.5)`; a path can join them: `[a.tip, b.tip]`.
- Place pieces before grouping; afterwards move the group.

## Repeat

`both((side, s) => …)`, `corners("84%", (at) => …)`, `around({ count, radius }, (at, i, deg) => …)`, `row({ count, gap }, (at, i) => …)`. Return the piece; pass `at` to `.on()` or `.under()`.

## Build and check

```sh
livwerk run table.livwerk.js --out out  # model.glb, sheet.png
livwerk ask table.livwerk.js            # problems as JSON, [] when clean
```

After each change, run, fix what is reported and look at `out/sheet.png`. Mark intended gaps `float: true`, overlaps `through: true`. `--var width=0.8` sets a parameter.

## More

Read `references/<page>.md` or run `livwerk help <page>`:

- shapes: outlines, hollow profiles, paths, text
- placement: gaps, rooms, measuring
- repetition: surfaces, rails, many copies
- materials: glass, wood, fabric, layers
- booleans: holes, fillets, melted forms
- surfaces: lofts, bending, wrapping
- joints: hinges, lids, assemblies
- parts: files, reusable parts, derive
- packages: npm models
- export: pictures, budgets, 3D printing
- checking: problems, errors

`livwerk help lathe .on` prints signatures; `livwerk help topics` lists trees, physics, film, sculpting.
