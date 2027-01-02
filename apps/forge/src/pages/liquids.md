<!-- liquid; drink; spill -->
# Liquids: pour, splash, get wet

```js
import { ball, box, film, go, lathe, pour, shot, wet } from "livwerk"

const table = box("table", { size: [0.9, 0.03, 0.6], mat: { color: "#7d5a42", rough: 0.4 } }).at([0, -0.03, 0])
const cup = lathe("cup", { profile: [[0, 0], [0.03, 0], [0.038, 0.095], [0.0355, 0.095], [0.028, 0.006], [0, 0.006]], mat: { color: "#e9e2d3", rough: 0.3 } }).on(table)
const plum = ball("plum", { radius: 0.03, mat: { color: "#5b2a4a", rough: 0.9 } }).on(table, { left: 0.15 })
wet([table, plum])
pour([0, 0.24, 0], { at: 0.2, for: 1.2, rate: 0.15, radius: 0.007, liquid: "tea" })
go(cup, { at: 1.9, for: 0.4, lean: { left: 84 }, about: [0.03, 0, 0] })
film({ size: [640, 360], fps: 24 })
shot(3, { look: table, from: { left: 15, up: 20 }, frame: "medium" })
```

Real volume moving in real time: it fills cups, runs over edges, spreads on the table and is carried and spilled by moving pieces.
settle(seconds) works too: the model keeps the liquid as it lies.

## pour: a stream
<!-- pour; pour tea; stream from a jug; tap -->

pour(from, { at, for, rate, radius, … }) returns the liquid. from is a spot on a piece (the stream follows it) or a point.
  of           the liquid, same as liquid: of: "tea"; liters: 0.1 is the whole amount, instead of rate
  rate 0.08    liters per second       radius 0.006  of the opening, meters
  speed        m/s, otherwise it follows from rate and radius
  dir          { down: 1 } or { left: 1, up: 0.2 }; otherwise away from the spot
  rough 0.3    how restless the stream is
  liquid       "water" "tea" "wine" "juice" "milk" "oil" "honey" "chocolate" "paint", or
               { kind: "water", color, clarity, viscosity, tension, density, mat }
  into         an earlier pour or splash: both become one body of liquid
  fine 1       2 doubles the detail and takes several times longer

clarity is the depth in meters at which a clear liquid shows its full color. viscosity in Pa s: water 0.001, honey 9.

## fluid: a filled container
<!-- fluid; tea in a cup; liquid standing still in a cup; aquarium; fill a glass; something floats; sinks -->

```js
import { box, film, fluid, go, lathe, mat, shot } from "livwerk"

box("table", { size: [0.5, 0.03, 0.3], mat: { color: "#7d5a42", rough: 0.4 } }).at([0, -0.03, 0])
const glass = lathe("glass", { profile: [[0, 0], [0.03, 0], [0.038, 0.095], [0.0355, 0.095], [0.028, 0.006], [0, 0.006]], mat: mat.glass() }).center([0, 0.0475, 0])
const cork = box("cork", { size: 0.018, mat: { color: "#c9975c", rough: 0.8 } }).center([0.005, 0.085, 0], { float: true })
fluid(glass, { fill: 0.7, liquid: "tea" })
go(cork, { fall: true })
go(glass, { at: 1, for: 0.4, lean: { left: 84 }, about: [0.03, 0, 0] })
film({ size: [640, 360] })
shot(2.4, { look: glass, from: { left: 15, up: 18 }, frame: 0.5 })
```

For a still picture `fluid(cup, { fill: 0.7, of: "tea" })` and `render` are enough.

fluid(container, { fill, liquid, into, fine }): fill is the share up to the brim. The container is a piece or a group of panes; it may have holes, be plugged, move and tip.
Falling pieces float or sink by their weight: piece.physics({ density }) or the usual weight of their material. Liquid presses on them, on cloth and on jelly.
Thick liquids flow slower, but honey stays runnier than the real one.

## splash: a burst
<!-- splash; drops; something falls into water -->

splash(spot, { at, volume, speed, spread, dir, liquid, into, fine })
  volume 0.05  liters       speed 2  m/s       spread 0.5  0 straight up, 1 flat
Use it where something drops in, or where a wave hits. event({ hit: [cup, table] }, ({ time, point }) => splash(point, { at: time })) times it by contact.

## wet: soaked surfaces
<!-- wet; soaked; rain on a surface -->

wet(piece, { dry, soak, amount, at, until })
  wet(shirt)                          darker and glossy wherever liquid touches it
  wet(shirt, { dry: 8 })              fades over about 8 s
  wet(shirt, { at: 1, amount: 0.8 })  all over from second 1, without any liquid
Wet cloth gets heavier, limper and clings. Pieces without wet() stay dry. Fur has its own: help fur wet.

## numbers: how much, how long
<!-- how much liquid; how long does it take -->

const run = simulate(3); run.of(tea) gives liters and the time of first contact, run.inside(tea, cup, 2) the share inside a piece at second 2.
Time per second of film on a laptop: a cup about 5 s, an aquarium of 7 liters about 40 s, both several times more while other programs compute.
