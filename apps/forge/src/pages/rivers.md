<!-- water; river; brook; stream; lake; swim; fish -->
# Rivers: open water with currents, foam and swimmers

```js
import { ball, box, film, go, limb, shot, water } from "livwerk"

const bed = box("bed", { size: [5, 0.1, 3.4], mat: { color: "#6b6250", rough: 0.95 } }).center([0, -0.55, 0])
ball("stone", { radius: [0.3, 0.2, 0.25], mat: { color: "#7d7a72", rough: 0.9 } }).center([-0.8, -0.2, 0.2], { float: true })
water("river", [4.8, 3], { depth: 0.5, flow: { right: 0.9 }, rough: 0.5 })
const fish = limb("fish", { path: [[0, -0.12, -0.25], [0, -0.1, 0], [0, -0.12, 0.3]], radius: [0.03, 0.06, 0.03], mat: { color: "#c76a3a", rough: 0.35 } })
go(fish, { swim: { left: 1.2 }, leap: { at: 1, up: 0.35, far: 0.6 } })
film({ size: [640, 360] })
shot(2.4, { look: [0, 0, 0], eye: [1.6, 1.5, 3.2], lens: 30 })
```

water(name, [x, z], { depth, flow, rough, foam, color, clear }) lies at height 0 or where .center puts it; what stands in it parts the current. Films only, and it needs a graphics card.
go(piece, { swim: { left: 1 } | [spots], for, wave, beat, leap: { at, up, far, spin } }) bends the piece along its way.

For cups, puddles and aquariums see help liquids. For the sea see help sky sea.
