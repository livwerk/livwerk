---
title: Materials and looks
description: Color, roughness, layers, and materials with real grain.
section: core
order: 3
---

There are two ways to dress a piece. `look` describes a surface with numbers. Materials such as `wood` and `stone` are blocks of stuff that you cut.

## Looks

```js livwerk
import { ball } from "livwerk"

const swatch = (i, skin) => ball("ball", { radius: 0.05 }).look(skin).at([0.3 - i * 0.12, 0, 0])
swatch(0, { color: "#c8553d", rough: 0.9 })
swatch(1, { color: "#c8553d", rough: 0.35 })
swatch(2, { color: "#c8553d", rough: 0.35, coat: 1 })
swatch(3, { color: "#d9a662", metal: 1, rough: 0.25 })
swatch(4, { color: "#dceef0", rough: 0.03, clear: 0.95 })
swatch(5, { color: "#ffcf87", glow: { color: "#ffb347", power: 2 } })
```

![Six spheres: matte, satin, lacquered, brass, glass and glowing](/docs/materials-1.webp)

| Key | Meaning |
| --- | --- |
| `color` | `"#rrggbb"` |
| `rough` | 0 mirror, 1 chalk |
| `metal` | 0 or 1 |
| `coat` | Clear lacquer on top |
| `clear`, `ior` | Solid transparency: water, thick glass |
| `alpha` | Opacity. 0.25 suits window glass |
| `sheen` | Soft highlight for fabric |
| `glow` | Emission: a color, or `{ color, power }` |

Pass the object to `.look()`, use it as `mat` in the shape's options, or store it with `look({ … })` and share it. A `mat` on a group reaches every child that has none of its own.

`each: { color: 0.1 }` varies the color from piece to piece. A row of planks looks better with it.

## Layers

Real surfaces are not one color. `on` stacks layers from the bottom up. Each layer has one shape, measured in millimeters.

```js livwerk
import { box, look } from "livwerk"

const brick = look({ color: "#a4513c", rough: 0.85, on: [
  { noise: 90, color: "#7f3a2c", mix: 0.5 },
  { grid: [215, 65], shift: 0.5, gap: 10, color: "#c9c0b2", bump: -4 },
  { foot: 250, color: "#6b6f58", mix: 0.5 },
] })
const wall = box("wall", { size: [1.4, 0.8, 0.2], round: 0.004, mat: brick })
box("cap", { size: [1.46, 0.06, 0.26] }).look({ color: "#b9b2a6", rough: 0.9, on: [
  { noise: 60, color: "#8f897e", mix: 0.5 },
  { edge: 8, color: "#d8d2c6", mix: 0.6 },
] }).on(wall)
```

![A brick wall with pale joints, a stone cap and a mossy tint near the ground](/docs/materials-2.webp)

- `noise`: cloudy patches. `[4, 40]` stretches them.
- `grid`: tiles, bricks and planks. `shift: 0.5` staggers the rows; `gap` is the joint.
- `drip`: runs down from edges.
- `top: 35`: faces within 35 degrees of straight up, for dust or snow.
- `foot: 250`: the lowest 250 mm.
- `hollow`: creases and joints.
- `edge`: worn edges.

A layer can change `color`, `rough`, `metal` and `bump`. `mix` sets how strongly it covers and `amount` how much area it takes.

## Materials you cut

```js livwerk
import { box, cyl, fabric, metal, stone, wood } from "livwerk"

const walnut = wood({ color: "#6d4a30", ring: 2.6, contrast: 0.4 })
const marble = stone({ color: "#ece6dc", dye: "#8a7f77", vein: 9, gap: 170 })
const base = box("base", { size: [0.5, 0.05, 0.3], round: 0.004 }).look(walnut.cut({ w: 0.5, d: 0.3, h: 0.05 }).polish(0.4))
const top = box("slab", { size: [0.3, 0.02, 0.3], round: 0.002 }).look(marble.cut({ w: 0.3, d: 0.3, h: 0.02 }).polish(0.8)).on(base, { left: 0.1 })
cyl("weight", { radius: 0.04, height: 0.05 }).look(metal({ color: "#b98a4e" }).cut().turned(0.5)).on(base, { right: 0.15 })
box("cloth", { size: [0.12, 0.006, 0.12], round: 0.002 }).look(fabric({ color: "#7d3b3b", thread: 1.2, twill: 2 }).cut()).on(top)
```

![A walnut base with a marble slab, a brass weight and a folded cloth](/docs/materials-3.webp)

Wood is a log with rings. A cut shows the grain that would be there, so the end of a board matches its top. The available materials are `wood`, `stone` (veined), `porous` (travertine), `rock` (granite), `cast` (concrete), `plaster`, `bark`, `metal`, `fabric`, `hide` (leather), `rind` and `crumb`.

Material settings are in millimeters. `.cut()` sizes are in meters. After cutting, chain finishing steps with a strength from 0 to 1: `polish`, `coat`, `fill`, `sheen`, `wear`, `turned`, `brush`, `tarnish`, `rain`.

Dress a whole group in one piece of wood with `group.material = walnut`. Neighboring parts then share grain without repeating it.

These materials take longer to compute than a plain `look`, since the texture is generated. In the Playground, block out the shape with a plain color and add the wood at the end.

Rind, crumb and metal textures are computed by the Livwerk engine when the model loads. A GLB opened in another viewer shows their base color and roughness only.
