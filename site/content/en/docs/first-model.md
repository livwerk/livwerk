---
title: Your first model
description: Build a small lantern from nothing, one relationship at a time.
section: start
order: 2
---

We will make a lantern: a base, four posts, a glowing candle, a roof and a ring to carry it by. Open the [Playground](/playground) and start with a blank file.

## Start with a base

```js livwerk
import { box } from "livwerk"

const base = box("base", { size: [0.16, 0.016, 0.16] })
```

Livwerk 0.10.0 requires an explicit import in each file that uses modeling functions. The runtime provides `"livwerk"` as a built-in module in the Playground and on the command line. There is nothing to install for this import. The npm package `@livwerk/cli` provides the `livwerk` command, not the functions you import in a model.

Sizes are in meters, written as width, height, depth. The first argument is a name. Names show up in error messages and in the exported file, so use real ones.

A box you do not place stands on the floor at the origin.

## Put posts on the corners

Replace the file with this version. The import now includes `corners`.

```js livwerk
import { box, corners } from "livwerk"

const base = box("base", { size: [0.16, 0.016, 0.16] })
const posts = corners("86%", (at) => box("post", { size: [0.011, 0.2, 0.011] }).on(base, at))
```

![Four thin posts standing near the corners of a square base](/docs/first-model-2.webp)

`corners` calls your function four times. Each time, `at` holds an offset toward one corner. `"86%"` means 86 percent of the way from the center to the edge. Change the base to `0.3` wide and the posts move out with it.

## Add the candle

Append this block to the posts example. It uses the existing `base` and imports only the two new shapes.

```js
import { cyl, lathe } from "livwerk"

const wax = cyl("wax", { radius: 0.03, height: 0.08, round: 0.004 }).on(base)
const flame = lathe("flame", { profile: [
  { radius: 0, height: 0 }, { radius: 0.007, height: 0.01 }, { radius: 0.004, height: 0.026 }, { radius: 0, height: 0.036 },
], curve: true }).on(wax)
```

`lathe` spins a profile around the vertical axis. Each point is a radius and a height. With `curve: true` the profile becomes a smooth curve.

## Finish it

Replace the whole file with the finished lantern. The two imports are now combined into one.

```js livwerk
import { box, cone, corners, cyl, lathe, look, params, torus } from "livwerk"

const { width, height, roof, metal } = params({
  width: { value: 0.16, min: 0.1, max: 0.3, unit: "m", note: "Width of the base" },
  height: { value: 0.2, min: 0.12, max: 0.4, unit: "m", note: "Height of the posts" },
  roof: { value: 0.07, min: 0.03, max: 0.14, unit: "m", note: "Height of the roof" },
  metal: { value: "#2b3a42", note: "Frame color" },
})
const frame = look({ color: metal, metal: 0.6, rough: 0.4 })

const base = box("base", { size: [width, 0.016, width], mat: frame })
const posts = corners("86%", (at) => box("post", { size: [0.011, height, 0.011], mat: frame }).on(base, at))
const plate = box("plate", { size: [width * 1.08, 0.012, width * 1.08], mat: frame }).at([0, 0.016 + height, 0])
const cap = cone("cap", { radius: width * 0.7, height: roof, segs: 4, mat: frame }).on(plate, { spin: 45 })
torus("ring", { radius: 0.022, tube: 0.003, mat: frame }).lay("front").on(cap.tip, { sink: 0.006 })

const wax = cyl("wax", { radius: 0.03, height: height * 0.4, round: 0.004 }).look({ color: "#f3e6cd", rough: 0.5 }).on(base)
lathe("flame", { profile: [
  { radius: 0, height: 0 }, { radius: 0.007, height: 0.01 }, { radius: 0.004, height: 0.026 }, { radius: 0, height: 0.036 },
], curve: true }).look({ color: "#ffd08a", glow: { color: "#ffb347", power: 3 } }).on(wax, { sink: 0.002 })
```

![A dark metal lantern with a pyramid roof, a carrying ring and a lit candle inside](/docs/first-model-3.webp)

Three things are new.

`params` declares what can change. In the Playground these become sliders and a color picker. On the command line they are flags: `--var height=0.3`.

`look` describes a surface. `rough` goes from 0, a mirror, to 1, chalk. `glow` makes the flame emit light in renders.

`.lay("front")` tips the ring upright before it is placed. A torus starts out flat on the ground.

## Try to break it

Change `.on(wax, { sink: 0.002 })` to `.on(wax, { gap: 0.03 })` and check the model. Livwerk reports that the flame is floating, how far it is from the wax, and which line put it there. [Checking and fixing](/docs/checking) covers what it looks for.

Next: [using the Playground](/docs/playground), or [placement](/docs/placement) for the full set of relationships.
