---
title: Budgets and export
description: Hit a triangle, draw call or file size target, and get files out.
section: advanced
order: 8
---

Every run with `--out` writes a GLB. It opens in Blender, Three.js and anything else that reads glTF.

## Set a budget

When adding these examples to an existing model, merge the imports at the top of the file. Import each name only once.

```js
import { budget } from "livwerk"

budget("mobile-web")
```

| Preset | Triangles | Draw calls | Texture memory | File |
| --- | --- | --- | --- | --- |
| `mobile-web` | 100,000 | 80 | 64 MB | 10 MB |
| `web` | 500,000 | 200 | 256 MB | 40 MB |
| `pc` | 3,000,000 | 1,000 | 1 GB | 200 MB |

Or name your own limits:

```js
import { budget } from "livwerk"

budget({ tris: 50000, draws: 60, tex: "64MB", file: "8MB" })
```

Without editing the script: `--budget web`, or `--budget tris=50000,file=8MB`. Livwerk simplifies meshes, merges materials and shrinks textures until the model fits. The `budget` section of `report.json` says what it did.

`detail("low")` lowers mesh density everywhere. `lowpoly(car, { tris: 45000 })` goes further: it builds a new low-poly mesh and bakes the detail into textures.

## Other formats

Import `livwerk` for low-level commands. Call `livwerk.file.save` after building the model, with an extension of your choice:

```js
import { livwerk } from "livwerk"

livwerk.file.save({ path: "out/part.stl", units: "mm" })
livwerk.file.save({ path: "out/part.obj" })
```

| Extension | For |
| --- | --- |
| `.glb` | Everything |
| `.obj` | Older tools |
| `.stl`, `.3mf` | 3D printing |
| `.fmesh` | Livwerk's own engine format. Also `--fmesh` |

## Procedural patterns in other viewers

A GLB carries procedural patterns as standard PBR textures, so Three.js, Blender and other glTF viewers show them. There is nothing to turn on. Identical pieces share one set of textures.

If file size matters more, save without the textures:

```js
import { livwerk } from "livwerk"

livwerk.file.save({ path: "out/wall.glb", bake: false })
```

Livwerk then lists the materials that lose detail. It also warns about effects that glTF cannot store, such as moving water.

## 3D printing

Pieces that overlap look fine on screen but confuse a slicer. Join them into one solid:

```js
import { box, cyl, union } from "livwerk"

const body = box("body", { size: [0.1, 0.1, 0.1] })
const handle = cyl("handle", { radius: 0.01, height: 0.14 }).at([0, 0.05, 0])
union("print", body, handle).look({ color: "#c9a56a" })
```

Then export for printing:

```sh
livwerk export part.livwerk.js --target print --out print
```

```text
Merged into one solid: 2696 triangles
Watertight: yes
Connected: one piece
Walls: thinnest 19.75 mm, printable
print/part.stl  0.1 MB, 100.0×100.0×190.0 mm
print/part.3mf  0.0 MB, 100.0×100.0×190.0 mm
```

Files are in millimeters at the size you modeled.
