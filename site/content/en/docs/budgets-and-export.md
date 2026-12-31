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

`look` layers are evaluated in the shader by Livwerk's own renderer. Another viewer does not have that shader. Pass `bake: true` to write them into textures:

```js
import { livwerk } from "livwerk"

livwerk.file.save({ path: "out/wall.glb", bake: true })
```

## 3D printing

Pieces that overlap look fine on screen but confuse a slicer. Fuse them first, then check the walls:

```js
import { livwerk } from "livwerk"

livwerk.mesh.fuse({ ids: ["body", "handle"], id: "print", floor: 0 })
livwerk.print.check({ ids: "print", fit: 120, min_wall: 0.0008 })
livwerk.file.save({ path: "out/print.3mf", ids: "print", fit: 120 })
```

`floor: 0` cuts the bottom flat. `fit: 120` scales the longest side to 120 mm.
