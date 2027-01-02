<!-- material; looks; color; paint it -->
# Materials

```
{ color: "#rrggbb", rough, metal }   rough: 0 mirror, 0.5 satin, 1 chalk. metal: 0 or 1
mat.brass()  mat.glass()             ready-made
wood({ … }).cut({ w, h, d })         a block you cut, in meters
```

Apply with `mat: skin` or `.look(skin)`; share one with `const oak = look(skin)`. A group's `mat` reaches every child without its own.

## basic: every surface value
<!-- kit look; shiny; matte; lacquer; glowing; light up; emissive -->

```
color   "#rrggbb"
rough   0 mirror, 0.5 satin, 1 chalk
metal   0 or 1
coat    0 to 1 clear lacquer: car paint, glazed ceramic
sheen   soft edge highlight for cloth
glow    brightness, 30 is a light bulb; or "#rrggbb", { color, power }; help light
each    { color: 0.1 } varies the color from piece to piece
```

Ready-made: `mat.brass()`, `mat.ceramic({ color })`, `mat.oak()`, `mat.leather()`, `mat.concrete()`, `mat.linen()`; all: `help mat words`, `help api MatSet`.

## words: ready-made materials
<!-- ready material; leather; marble; gold; chrome -->

```
oak walnut maple pine cherry mahogany teak ash birch ebony   { color, finish: raw satin oiled lacquered }
leather { color, grain, age }   suede linen denim wool paper
concrete { finish: smooth polished formed, pores }   stone terrazzo marble granite terracotta
water { tint, clarity, ripple }   jelly { color, clarity }   ice { frost, cracks }   glass frostedGlass gem
gold silver brass copper steel chrome { finish: polished satin brushed aged }
ceramic pearl plastic rubber carPaint satin silk velvet emissive
```

Sizes are real: grain, pores and threads stay the same on a big or small piece. `clarity`: meters you can see into the water. What each renderer shows: `help styles support`.

## layers: bricks, dirt, worn edges, patterns
<!-- bricks; tiles; planks; dirt; rust; moss; worn edges; stains; pattern; checkered pattern; checkered cloth two colors; stripes; image texture on cloth -->

`on` stacks patterns bottom up. Pattern sizes are **millimeters**, unlike everything else.

```js
import { box, look } from "livwerk"

const brick = look({ color: "#a4513c", rough: 0.85, on: [
  { noise: 90, color: "#7f3a2c", mix: 0.5 },
  { grid: [215, 65], shift: 0.5, gap: 10, color: "#c9c0b2", bump: -4 },
  { foot: 250, color: "#6b6f58", mix: 0.5 },
] })
const wall = box("wall", { size: [1.4, 0.8, 0.2], mat: brick })
box("cap", { size: [1.46, 0.06, 0.26] }).look({ color: "#b9b2a6", rough: 0.9, on: { edge: 8, color: "#d8d2c6", mix: 0.6 } }).on(wall)
```

One shape per layer:

```
noise: 90 or [4, 40]   clouds, stretched clouds
grid: [w, h]           tiles, bricks, planks; gap: joint, shift: stagger
grid: [w, 0]           stripes; gap: how wide
drip: [w, length]      runs
top: 35                faces within 35 degrees of up
foot: 250              the lowest 250 mm
hollow, edge           creases, worn edges
```

Each layer sets `color`, `rough`, `metal` or `bump` (mm). `mix`: strength; `amount`: share covered.

Checkered cloth in two colors: stripes both ways, darker where they cross. Your own picture: `look({ image: "cloth.png" })`.

```js
const check = look({ color: "#f4efe4", rough: 0.9, on: [0, 90].map((turn) => ({ grid: [60, 0], gap: 30, turn, color: "#b8322c", mix: 0.6, bump: 0 })) })
```

## wood: wood, stone, metal and cloth cut from stock
<!-- kit stock; stock; wood grain; cut stone; brushed metal; woven fabric -->

Describe the stock in millimeters, cut it to the piece in meters, then finish it.

```js
import { box, cyl, fabric, metal, stone, wood } from "livwerk"

const walnut = wood({ color: "#6d4a30", ring: 2.6, contrast: 0.4 })
const marble = stone({ color: "#ece6dc", dye: "#8a7f77", vein: 9, gap: 170 })
const base = box("base", { size: [0.5, 0.05, 0.3] }).look(walnut.cut({ w: 0.5, d: 0.3, h: 0.05 }).polish(0.4))
box("slab", { size: [0.25, 0.02, 0.25] }).look(marble.cut({ w: 0.25, d: 0.25, h: 0.02 }).polish(0.8)).on(base, { left: 0.1 })
cyl("weight", { radius: 0.04, height: 0.05 }).look(metal({ color: "#b98a4e" }).cut().turned(0.5)).on(base, { right: 0.09 })
box("cloth", { size: [0.12, 0.006, 0.12] }).look(fabric({ color: "#7d3b3b", thread: 1.2, twill: 2 }).cut()).on(base, { right: 0.19 })
```

- Cut `w h` for an upright face, `w d` for a flat one, all three for a solid block.
- `group(…).material = walnut` dresses an assembly from one log.
- Stock: `wood stone porous rock cast plaster bark metal fabric hide rind crumb`.
- Finishes, 0 to 1: `polish coat fill sheen wear turned brush tarnish rain`.
- Each new cut computes a texture: shape with a plain color first.

Photo textures: `help assets`.

## glass: glass, water, see-through
<!-- window; transparent; see through; clear plastic -->

```
mat.glass()    ready-made; also frostedGlass, water, ice
clear, ior     solid transparency: thick glass, water
alpha          opacity; 0.25 suits thin window glass
```

```js
import { box, cyl, mat } from "livwerk"

const sill = box("sill", { size: [0.4, 0.03, 0.2], mat: { color: "#e9e2d3", rough: 0.6 } })
cyl("tumbler", { radius: 0.035, height: 0.1, mat: mat.glass() }).on(sill, { left: 0.1 })
box("pane", { size: [0.15, 0.2, 0.004], mat: { color: "#dfe7e4", rough: 0.05, alpha: 0.25 } }).on(sill, { right: 0.08 })
```
