---
title: Scene queries
description: Measure the model from inside the script or from the command line.
section: core
order: 7
---

Pieces can answer questions while the script runs. Use the answers to place the next piece.

```js livwerk
import { ball, look, rand, rod } from "livwerk"

const rock = ball("rock", { radius: [0.3, 0.16, 0.22], noise: { amount: 0.03, freq: 5, seed: 4 } }).look({ color: "#8c8880", rough: 0.95 })
const moss = look({ color: "#5d7f45", rough: 0.95 })

for (const hit of rock.sampleSurface({ count: 60, seed: 2 })) {
  if (hit.normal[1] < 0.55) continue
  ball("tuft", { radius: 0.014 + 0.012 * rand(hit.point[0] * 1000) }).look(moss).on(hit, { sink: 0.008, through: true })
}
const flag = rock.surface({ height: 0.24, azimuth: 30 })
rod("pin", { radius: 0.005, height: 0.16 }).look({ color: "#c8553d" }).on(flag, { sink: 0.004 })
```

![A gray rock with tufts of moss on its upper faces and a red pin stuck in its side](/docs/scene-queries-1.webp)

`sampleSurface` returns points on the real, noisy surface. Each hit has a `point`, a `normal` and the piece it belongs to, and works anywhere a position does.

## On any piece

| Call | Returns |
| --- | --- |
| `bounds()` | `{ min, max, size, center }` |
| `volume()` | Cubic meters |
| `raycast({ origin, direction })` | First hit, or `null` |
| `closestPoint(p)` | Nearest point on the surface |
| `surface({ height, azimuth })` | The outside at a height and compass angle. 0 is the front, positive turns toward the picture's left |
| `section({ axis: "y", at: 0.3 })` | Outlines, area and size of a slice |
| `distanceTo(x)` | Distance and the two nearest points |
| `contains(p)`, `overlaps(x)` | `true` or `false` |

All in world coordinates and meters.

## On the scene

These calls assume a furnished scene with two chairs, a cup and pieces bound to `table` and `lamp`.

```js
import { scene } from "livwerk"

scene.get("chair#2")
scene.issues()
scene.neighbors("cup")
scene.visible({ look: table, from: { left: 30, up: 15 } }, "cup")
scene.sweep(lamp)
```

Pieces that share a name are numbered `chair#1`, `chair#2` in the order they were made. Pieces in a group are reached with a dot: `chair#2.back`.

## From the command line

The same questions work without editing the script:

```sh
livwerk ask stool.livwerk.js list
livwerk ask stool.livwerk.js bounds seat
livwerk ask stool.livwerk.js distance rung#1 seat
```

```text
{"parts":["leg×3","rung×3","seat"],"size":[0.34,0.462,0.363]}
```

Output is JSON on standard output, so it pipes well.

## Read a part without opening it

`scene.describe(part)` lists parameters, ranges, presets and slots of an imported part. That is how you, or an AI, can use someone else's model without reading its source.

```js
import { livwerk, scene } from "livwerk"
import Lamp from "./lamp.livwerk.js"

livwerk.echo(scene.describe(Lamp, { param: "height" }))
```
