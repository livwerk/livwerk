# Physics: falling, breaking, cloth, soft bodies

Mark what moves with go, then settle(seconds); the model keeps the final state. Pieces without go are fixed obstacles. Same source, same result.

```js
import { box, go, rand, settle } from "livwerk"

const crate = box("crate", { size: [0.3, 0.02, 0.3], mat: { color: "#a9764a", rough: 0.7 } })
for (let i = 0; i < 10; i++) {
  const block = box("block", { size: 0.05, mat: { color: i % 2 ? "#c8553d" : "#2f6690", rough: 0.5 } })
    .center([0.05 * (rand(i) - 0.5), 0.12 + i * 0.06, 0.05 * (rand(i + 50) - 0.5)], { spin: 360 * rand(i + 90), float: true })
  go(block, { fall: true })
}
settle(3)
```

```js
import { cloth, cyl, go, settle } from "livwerk"

cyl("stand", { radius: 0.12, height: 0.3, round: 0.01, mat: { color: "#8d6a4f", rough: 0.6 } })
const sheet = cloth("cloth", { size: [0.6, 0.6], mat: { color: "#b5452f", rough: 0.9 } }).center([0, 0.34, 0], { float: true })
go(sheet, { cloth: true })
settle(2)
```

Options of go:
  fall: true          falls freely
  cloth: true         drapes; pin: "top" or a spot holds it
  jelly: true         soft
  break: 30           about 30 pieces when hit hard; tough, inner
  push: { left: 4 }   starting velocity, m/s; turn and spin in degrees per second
  bounce grip heavy   bounciness, friction, mass factor
  stiff               cloth and soft bodies, 0 to 1
wind({ left: 4 }) blows on cloth.

The motion is saved: a new camera, light, color or material reuses it, and the run says so. simulate(2) computes it without a film or a picture.
