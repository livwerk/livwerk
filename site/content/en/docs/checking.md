---
title: Checking and fixing
description: Livwerk reports floating, colliding and hidden parts, and how to fix them.
section: core
order: 6
---

After a run Livwerk looks at the finished geometry for mistakes that are easy to miss in a picture. Here is a model with two of them:

```js livwerk
import { ball, box, corners, cyl } from "livwerk"

const table = box("table", { size: [0.8, 0.04, 0.5] }).look({ color: "#b07c4c", rough: 0.5 }).at([0, 0.4, 0])
corners("88%", (at) => box("leg", { size: [0.04, 0.4, 0.04] }).look({ color: "#b07c4c", rough: 0.5 }).under(table, at))
cyl("cup", { radius: 0.04, height: 0.09 }).look({ color: "#c8553d" }).at([0.2, 0.47, 0])
ball("marble", { radius: 0.015 }).look({ color: "#2f6690" }).center([-0.2, 0.42, 0])
```

![A table with a cup hovering just above it](/docs/checking-1.webp)

```sh
livwerk ask table.livwerk.js
```

The cup floats 30 mm above the table. The marble is buried inside the tabletop, so nobody will ever see it. The answer is a JSON list, shown here with line breaks. Each entry names the pieces, gives the distance, the line that created the piece, and usually a fix you can paste:

```json
[
  {
    "n": 1, "kind": "悬空", "who": "cup", "with": "table",
    "gap": 0.03, "at": [0.171, 0.455, -0.0202],
    "line": "table.livwerk.js:5", "fix": "shift({ down: 0.03 })"
  },
  {
    "n": 2, "kind": "看不见", "who": "marble", "with": "table",
    "text": "marble 整个埋在 table 里面",
    "at": [-0.2, 0.42, 0], "line": "table.livwerk.js:6"
  }
]
```

The Playground shows the same list under the viewport.

## What it looks for

| `kind` | Meaning | Usual fix |
| --- | --- | --- |
| 悬空 (floating) | Touches nothing that reaches the ground | Use `.on()` or `.against()` instead of a coordinate, or apply the `shift` |
| 穿模 (overlapping) | Two pieces pass through each other | Move one, or `union` them if they are one object |
| 看不见 (hidden) | Completely inside something else | Move it out or delete it |
| 重面 (coplanar) | Two faces share a plane and will flicker | Offset one by a millimeter or two |
| 碎片 (fragment) | Part of a piece is cut off from the rest | Check the boolean or the path that made it |
| 没落稳 (unstable) | Center of mass is outside its support | Widen the base or move it |
| 比例怪 (odd scale) | Far smaller or larger than its siblings | Often a typo in a size |
| 没材质 (no material) | The piece has no look | Add `.look()` or a `mat` on the group |
| 贴图拉伸 (stretched texture) | A pattern is distorted on part of the piece | Cut the material to the piece's real size |

## When it is on purpose

A shaft goes through a wheel. A hummingbird hovers. Say so and the check stays quiet:

```js
import { ball, rod } from "livwerk"

rod("axle", { radius: 0.01, height: 0.3, through: true })
ball("moon", { radius: 0.1, float: true })
```

Pieces inside one `group` may intersect each other without a report, since that is how most joints are modeled. Livwerk mentions the largest ones in a note.

## Look at it

```sh
livwerk inspect table.livwerk.js --out check.png
livwerk inspect table.livwerk.js cup --show persp,wire --out cup.png
livwerk inspect table.livwerk.js --section y=0.42 --out cut.png
```

Numbers in the picture match `n` in the list. `--show` takes `persp`, `explode`, `depth`, `normal`, `wire` and `zebra`. `--section` slices the model. `--diff 3` compares with step 3.

## When the script stops

Errors name the problem and the line. The most common ones, with the original messages, are in [Common errors](/docs/errors).
