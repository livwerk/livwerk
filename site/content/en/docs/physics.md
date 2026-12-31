---
title: Physics, cloth and soft bodies
description: Let things fall, break, drape and wobble, then keep the result.
section: advanced
order: 5
---

Mark what should move with `go`, then call `settle`. The model keeps the state after that many seconds.

```js livwerk
import { box, go, rand, settle } from "livwerk"

const crate = box("crate", { size: [0.3, 0.02, 0.3] }).look({ color: "#a9764a", rough: 0.7 })
const colors = ["#c8553d", "#d99a4e", "#5b8e7d", "#2f6690"]
for (let i = 0; i < 14; i++) {
  const block = box("block", { size: [0.05, 0.05, 0.05], round: 0.004 }).look({ color: colors[i % 4], rough: 0.5 })
    .center([0.05 * (rand(i) - 0.5), 0.12 + i * 0.06, 0.05 * (rand(i + 50) - 0.5)], { spin: 360 * rand(i + 90), float: true })
  go(block, { fall: true })
}
settle(3)
```

![Colored blocks that have tumbled onto and around a small board](/docs/physics-1.webp)

Anything without `go` is a fixed obstacle.

| Option | Effect |
| --- | --- |
| `fall: true` | Falls freely |
| `break: 30` | Shatters into about 30 pieces when hit hard |
| `cloth: true` | Drapes. `pin` holds an edge or a spot |
| `jelly: true` | Soft and wobbly |
| `push: { left: 4, up: 1 }` | Starting velocity, m/s |
| `turn`, `spin` | Starting rotation, degrees per second |
| `bounce`, `grip`, `heavy` | Bounciness, friction, mass |
| `tough`, `inner` | How hard it is to break, and the material inside |
| `stiff` | Stiffness of cloth and soft bodies, 0 to 1 |

## Cloth

```js livwerk
import { cloth, cyl, fabric, go, settle } from "livwerk"

const stand = cyl("stand", { radius: 0.12, height: 0.3, round: 0.01 }).look({ color: "#8d6a4f", rough: 0.6 })
const sheet1 = cloth("cloth", { size: [0.6, 0.6] }).look(fabric({ color: "#b5452f", thread: 1.5 }).cut()).center([0, 0.34, 0], { float: true })
go(sheet1, { cloth: true })
settle(2)
```

![A red cloth draped over a round stand, falling in folds](/docs/physics-2.webp)

Start the cloth just above what it should land on. `wind({ left: 4 })` blows on it.

## Results repeat

The simulation is deterministic. The same source gives the same pile on every run, so you can keep it in version control like anything else. Change a `seed` or nudge a starting position to get a different one.

Simulation is the slowest thing you can put in a script. Work on the model with `settle` commented out.
