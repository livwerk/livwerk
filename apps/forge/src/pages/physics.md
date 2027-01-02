<!-- simulation; collapse; pile of things; settle; wind -->
# Physics: falling, breaking, cloth, jelly

Mark what moves with go, then settle(seconds); the model keeps the final state. Or write shot(…) and the film shows it move. Pieces without go are fixed obstacles. Shorter: of, help matter.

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

Options of go, beside at (when it starts):
  fall: true          falls freely
  cloth: true         drapes; help physics cloth
  jelly: true         wobbles and springs back; help physics jelly
  break: 30           about 30 pieces when hit hard; tough, inner
  push: { left: 4 }   starting velocity, m/s; turn and spin in degrees per second
  bounce grip heavy   bounciness, friction, mass factor. Without them piece.physics({ mass, friction, bounce }) counts
  stiff               cloth and jelly, 0 to 1
wind({ left: 4 }) blows on cloth and ropes. Ropes and chains: help ropes.

The motion is saved: a new camera, light, color or material reuses it, and the run says so.

## cloth: pins, letting go, grabbing
<!-- cloth; flag; curtain; tablecloth; towel; clothes; a flag waving; blowing in the wind -->

```js
import { box, cloth, cyl, film, go, shot } from "livwerk"

cyl("stand", { radius: 0.12, height: 0.3, round: 0.01, mat: { color: "#8d6a4f", rough: 0.6 } })
const hand = box("hand", { size: 0.04, mat: { color: "#e0b090" } }).center([0.3, 0.34, 0.3], { float: true })
const sheet = cloth("cloth", { size: [0.6, 0.6], mat: { color: "#b5452f", rough: 0.9 } }).center([0, 0.34, 0], { float: true })
go(sheet, { cloth: true, pin: { spot: [0.3, 0.34, 0.3], by: hand, from: 0.8, until: 2 } })
go(hand, { at: 1, for: 1, to: { up: 0.4, left: 0.5 } })
film({ size: [640, 360] })
shot(3, { look: sheet, frame: "medium" })
```

pin: "top" | "corners" | a spot, or a list of them. { spot, from, until, by } holds from one second to another; by: another piece that carries it.
Cloth slides over moving pieces, characters and jelly, pushes back on falling ones, and keeps its layers apart.
of: cotton linen silk satin wool denim velvet leather gives weight, stiffness and look; then it needs no go.
cloth(name, { size, cell }): cell is the mesh step in meters. Layers stay about one cell apart, so a smaller cell folds thinner and costs more.

## jelly: soft solids that keep their volume
<!-- jelly; pudding; wobble; rubber; squishy -->

```js
import { ball, cyl, go, settle } from "livwerk"

const pad = cyl("pad", { radius: 0.13, height: 0.1, round: 0.02, mat: { color: "#e2604a", rough: 0.1, clear: 0.9, ior: 1.35 } })
const hero = ball("hero", { radius: 0.04, mat: { color: "#39424c", rough: 0.4 } }).center([0, 0.4, 0], { float: true })
go(pad, { jelly: true, spring: 0.5 })
go(hero, { fall: true })
settle(1)
```

  stiff 0.3    0 pudding, 1 rubber
  spring 0.5   throws whatever lands on it 0.5 m up
  damp 2.5     how soon the wobble dies
  fine 1       more cells, for thin or detailed shapes
  pin          holds a side; until lets go

## simulate: numbers instead of pictures
<!-- simulate; when does it land; speed of an impact -->

```js
import { box, cloth, go, simulate } from "livwerk"

const table = box("table", { size: [0.5, 0.02, 0.5], mat: { color: "#8d6a4f", rough: 0.6 } })
const sheet = cloth("sheet", { size: [0.4, 0.4], mat: { color: "#b5452f", rough: 0.9 } }).center([0, 0.3, 0], { float: true })
go(sheet, { cloth: true })
const run = simulate(2)
console.log(run.landed(sheet), run.of(sheet), run.at(sheet, [0, 1, 2]))
```

  run.hits(a, b)     every impact: time, a, b, at, normal, velocity, speed, impulse
  run.landed(piece)  seconds until it first touches something
  run.at(piece, t)   center, low, high, velocity; a list of times gives a list
  run.of(piece)      cloth: landed, still, stretch, deep, crossings. jelly: volume. rope: stretch, pull in newtons, pieces
  run.calm run.fault run.ms    at rest at the end, what went wrong, time it took
A film or settle of the same length reuses it.
