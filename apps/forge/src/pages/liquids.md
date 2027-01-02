# Liquids: pour, splash, get wet

```js
import { ball, box, film, go, lathe, pour, shot, wet } from "livwerk"

const table = box("table", { size: [0.9, 0.03, 0.6], mat: { color: "#7d5a42", rough: 0.4 } }).at([0, -0.03, 0])
const cup = lathe("cup", { profile: [[0, 0], [0.03, 0], [0.038, 0.095], [0.0355, 0.095], [0.028, 0.006], [0, 0.006]], mat: { color: "#e9e2d3", rough: 0.3 } }).on(table)
const plum = ball("plum", { radius: 0.03, mat: { color: "#5b2a4a", rough: 0.9 } }).on(table, { left: 0.15 })
wet([table, plum])
pour([0, 0.24, 0], { at: 0.2, for: 1.2, rate: 0.15, radius: 0.007, liquid: "tea" })
go(cup, { at: 1.9, for: 0.4, lean: { left: 95 }, about: [0.034, 0, 0] })
film({ size: [640, 360], fps: 24 })
shot(3, { look: table, from: { left: 15, up: 20 }, frame: "medium" })
```

Real volume moving in real time: it fills cups, runs over edges, spreads on the table and is carried and spilled by moving pieces.
settle(seconds) works too: the model keeps the liquid as it lies.

## pour: a stream

pour(from, { at, for, rate, radius, … }) returns the liquid. from is a spot on a piece (the stream follows it) or a point.
  rate 0.08    liters per second       radius 0.006  of the opening, meters
  speed        m/s, otherwise it follows from rate and radius
  dir          { down: 1 } or { left: 1, up: 0.2 }; otherwise away from the spot
  rough 0.3    how restless the stream is
  liquid       "water" "tea" "wine" "juice" "milk" "oil" "honey" "chocolate" "paint", or
               { kind: "water", color, clarity, viscosity, tension, density, mat }
  into         an earlier pour or splash: both become one body of liquid
  fine 1       2 doubles the detail and takes several times longer

clarity is the depth in meters at which a clear liquid shows its full color. viscosity in Pa s: water 0.001, honey 9.

## splash: a burst

splash(spot, { at, volume, speed, spread, dir, liquid, into, fine })
  volume 0.05  liters       speed 2  m/s       spread 0.5  0 straight up, 1 flat
Use it where something drops in, or where a wave hits. event({ hit: [cup, table] }, ({ time, point }) => splash(point, { at: time })) times it by contact.

## wet: soaked surfaces

wet(piece, { dry, soak, amount, at, until })
  wet(shirt)                          darker and glossy wherever liquid touches it
  wet(shirt, { dry: 8 })              fades over about 8 s
  wet(shirt, { at: 1, amount: 0.8 })  all over from second 1, without any liquid
Wet cloth gets heavier, limper and clings. Pieces without wet() stay dry. Fur has its own: help fur wet.

## river: open water with currents, foam and swimmers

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

## numbers: how much, how long

const run = simulate(3); run.of(tea) gives liters and the time of first contact, run.inside(tea, cup, 2) the share inside a piece at second 2.
Cost grows with liters / grain³: 0.2 liters take roughly 4 to 15 s per second of film.
