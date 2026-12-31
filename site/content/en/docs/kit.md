---
title: Kit reference
description: Modeling functions grouped by task, with signatures.
section: reference
order: 1
---

In Livwerk 0.10.0, every file must explicitly import the Kit names it uses. The Playground and the command line provide the built-in module `"livwerk"`. Do not install a package named `livwerk` or import modeling functions from `@livwerk/cli`, the npm package for the command line.

```js
import { box, look } from "livwerk"

const oak = look({ color: "#b9824f", rough: 0.5 })
box("base", { size: [0.2, 0.02, 0.2] }).look(oak)
```

Import the function `look` when calling `look(…)`, but not for the method `.look(…)`. The same distinction applies to `union`, `subtract` and `intersect`. Lengths are meters and angles are degrees unless noted. The full TypeScript declarations come from `livwerk types --out livwerk.d.ts`.

Every shape accepts a leading name and a trailing options object. Shared options:

| Option | Meaning |
| --- | --- |
| `mat` | A look or a material |
| `round` | Edge rounding, or `0` / `false` for none |
| `segs` | Sides around |
| `noise` | `{ amount, freq, octaves, seed }` roughens the shape |
| `crease` | Angle above which edges stay sharp |
| `float` | Meant to hover |
| `through` | Meant to pass through other pieces |

## Shapes

| Function | Notes |
| --- | --- |
| `ball(name, { radius: radius \| [rx, ry, rz] })` | |
| `box(name, { size: [width, height, depth] })` | |
| `cyl(name, { radius, height, top })` | `top`: upper radius |
| `cone(name, { radius, height })` | |
| `rod(name, { radius, height, top })` | |
| `torus(name, { radius, tube })` | |
| `lathe(name, { profile: [{ radius, height, round }…], curve })` | |
| `plate(name, { outline: [[x, y]…], depth, holes })` | Seen from the front |
| `slab(name, { outline: [[left, front]…], depth, holes })` | Seen from above |
| `tube(name, { path: [point…], radius, curve, sag, over, section, loop, scale, twist, to })` | |
| `limb(name, { path: [point…], radius: […], flat, over })` | |
| `ribbon(name, { path: [point…], width, thick, up, side })` | |
| `loft(name, { sections: [{ at, section, turn, scale, point }…], curve, loop, caps, up })` | |
| `sheet(name, { lines: rows, thick, through, fit, guides, both, face })` | |
| `fill(name, { edges: [edge…], smooth, thick })` | |
| `panel(name, { base, inside, outside, gap, hem, round, thick, lip })` | |
| `dent(name, { base, from, edges, depth })` | |
| `words(name, { text, size, depth, font })` | |
| `cloth(name, { size: [width, depth] })` | For `go(…, { cloth: true })` |
| `solid(name, { pos, tris, uv, color } \| id)` | Your own mesh |

Ready-made shapes: `press` (pressed metal), `fruit`, `loaf` and `book`.

## Placement

| Method | |
| --- | --- |
| `.on(x, o)` `.under(x, o)` `.hang(x, o)` `.against(x, o)` | Contact |
| `.beside(piece, side, o)` `.inside(piece, o)` | |
| `.pin(where, { by })` | Point to point |
| `.at([x, y, z])` `.center([x, y, z])` | Coordinates |
| `.shift({ left, up, front… })` | Nudge |
| `.lay(direction)` | Lay down before placing |

Options: `sink`, `gap`, `lean`, `spin`, `by`, `follow`, and offsets `left right up down front back` in meters or percent.

Spots: `.top .bottom .left .right .front .back .above .tip .root`, `.along(t)`, `.spot(name)`, `.corner(a, b, c)`. Refine with `.turn({ … })` in degrees or `.slide({ … })`.

Lines for assemblies: `.axis`, `.hole(name)`, `.holes(name)`, `.edge(a, b)`.

## Changing a piece

| Method | |
| --- | --- |
| `.look(skin)`, `.material = m` | Dress it |
| `.set(size)` | Change its dimensions |
| `.grow(k \| [x, y, z])` | Scale |
| `.round(r, where)` | Round edges |
| `.noise({ amount, freq })` | Roughen |
| `.mirror()` `.clone(name)` | |
| `.bend(o)` `.twist(deg)` `.taper(k)` `.wrap(piece, o)` | Deform |
| `.union(…)` `.subtract(…)` `.intersect(…)` `.fillet(r, point)` | Booleans |
| `.tree()` `.inner(name)` `.select({ name, kind, part, provide })` | Look inside |
| `.guide()` | Use for measuring only; not exported |
| `.build()` | Build now, return the id for `livwerk.*` |

## Combining and repeating

| Function | |
| --- | --- |
| `group(name, pieces, { mat, spots, slots })` | |
| `union`, `subtract`, `intersect` | `(name, a, b…, { round, chamfer, blend, skin, keep })` |
| `assemble(name, pieces, rules)` | See [Mechanisms](/docs/mechanisms) |
| `both(fn)` `corners(inset, fn)` `around(o, fn)` `row(o, fn)` `scatter(o, fn)` | |
| `crowd(name, kinds, rules)` | Instances |
| `garden(name, plants, o)` | Planting by light and water |

## Joints and motion

`.hinge(side, [min, max])`, `.rail(direction, [min, max])`, `.collide(shape)`. On assemblies: `.pose(values)`, `.drag(spot, to)`, `.joints()`, `.free()`.

`go(piece, o)`, `settle(seconds)`, `wind(o)`. For video: `film`, `shot`, `fire`, `smoke`.

## Materials

`look(skin)` and, as cut stock: `wood stone porous rock cast plaster bark metal fabric hide rind crumb`. Each has `.with(o)` and `.cut(o)`. After cutting: `polish coat fill sheen wear turned brush tarnish rain split ripe bloom bake`.

`moss(on, o)` and `snow(on, o)` cover upward faces.

## Parameters and numbers

| Function | |
| --- | --- |
| `params({ name: { value, min, max, step, of, unit, note, role } })` | |
| `tune(name, { value, min, max })` | One number, for `livwerk fit` |
| `rand(n)` | Repeatable random, 0 to 1 |
| `sind cosd tand asind acosd atand atan2d` | Trigonometry in degrees |
| `clamp(x, lo, hi)` `lerp(a, b, t)` `mod(a, b)` | |

## Scene

Use `import { scene } from "livwerk"` and call queries as methods of `scene`.

`scene.between(a, b, { gap })` returns a `Room` with `split`, `inset`, `face`, `avoid`, `fit`, `width`, `height`, `depth`, `size` and `center`.

`scene.contour(points)` returns an outline with `offset`, `round`, `sample`, `segment`, `points` and `length`.

Queries: `get list bounds raycast closestPoint sampleSurface neighbors issues floating intersections visible section sweep seam describe picture`.

## Output

`render(style, o)`, `budget(target)`, `detail(level)`, `lowpoly(pieces, o)`.

## Lower level

Use `import { livwerk } from "livwerk"` for the low-level API. `livwerk.<group>.<command>({ … })` reaches a few hundred commands for meshes, UVs, baking, sculpting, rigs and files. `livwerk help groups` lists the groups and `livwerk help mesh.fuse` explains one command. The Kit covers most modeling, so reach for these only when it does not.
