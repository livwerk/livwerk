---
title: Make a package and remix it
description: Ada publishes a lamp. Ben installs it, changes it, and puts it on a table.
section: packages
order: 2
---

This walkthrough uses two people and two folders. Use Livwerk 0.10.0 and Bun for both projects. Each file imports its own modeling functions from the built-in `"livwerk"` module. Bun installs the lamp package, not the modeling functions.

```text
ada/ripple-lamp/        the package
ben/reading-corner/     the project that uses it
```

## Ada writes the lamp

The knob is its own part, so that others can replace it:

```js file=ripple-lamp/ball-knob.livwerk.js
import { ball } from "livwerk"

export const part = {
  name: "Ball knob",
  provide: "lamp.knob",
  params: { size: { value: 0.012, min: 0.008, max: 0.02, unit: "m" }, metal: { value: "#d9a662", role: "hardware" } },
}

export default ({ size, metal }) =>
  ball("ball knob", { radius: size }).look({ color: metal, metal: 1, rough: 0.25 })
```

`provide` names the interface this part satisfies. It is a string you choose. Two parts are interchangeable when they agree on it.

The lamp declares a slot that accepts that interface:

```js file=ripple-lamp/lamp.livwerk.js
import { around, box, cosd, cyl, group, look } from "livwerk"
import BallKnob from "./ball-knob.livwerk.js"

export const part = {
  name: "Ripple lamp",
  provide: "lighting.table-lamp",
  slots: { knob: { type: "lamp.knob", note: "Sits on the cap, up to 40 mm across" } },
  params: {
    height: { value: 0.26, min: 0.14, max: 0.42, unit: "m", note: "Height of the light" },
    radius: { value: 0.1, min: 0.06, max: 0.16, unit: "m", note: "Radius of the ring of fins" },
    fins: { value: 44, min: 12, max: 72, step: 1, note: "How many fins" },
    wave: { value: 0.5, min: 0, max: 0.8, note: "How deep the wave cuts" },
    timber: { value: "#b8673a", role: "wood" },
    lacquer: { value: "#24323b", role: "accent" },
  },
  presets: { tall: { height: 0.4, radius: 0.08, fins: 36 } },
}

export default ({ height, radius, fins, wave, timber, lacquer }, { knob: Knob = BallKnob }) => {
  const dark = look({ color: lacquer, rough: 0.32, coat: 0.3 })
  const base = cyl("base", { radius: radius + 0.02, height: 0.016, round: 0.005, mat: dark })
  const core = cyl("core", { radius: radius * 0.76, height, round: 0.004 })
    .look({ color: "#fff1dc", rough: 0.6, glow: { color: "#ffcf8c", power: 1.4 } }).on(base)
  const cap = cyl("cap", { radius: radius * 0.84, height: 0.012, round: 0.004, mat: dark }).on(core)
  const knob = Knob().on(cap)
  const ring = around({ count: fins, radius }, (at, i) =>
    box("fin", { size: [0.007, height * (1 - wave * (0.5 - 0.5 * cosd((1080 * i) / fins))), 0.022], round: 0.003 })
      .look({ color: timber, rough: 0.5 }).on(base, at))
  return group("ripple lamp", [base, core, cap, knob, ...ring], { slots: { knob }, spots: { top: cap.top } })
}
```

Four details make this pleasant to reuse:

- The function receives slot replacements as its second argument, with `BallKnob` as the default.
- `group` is told which child fills the slot, so tools can point at it.
- Colors have a `role`, so a user can re-theme the lamp without knowing the parameter names.
- The `top` spot lets others put something on the lamp.

Then the manifest:

```json file=ripple-lamp/package.json
{
  "name": "@ada/ripple-lamp",
  "version": "1.0.0",
  "license": "MIT",
  "files": ["*.livwerk.js", "LICENSE"],
  "exports": {
    ".": "./lamp.livwerk.js",
    "./ball-knob": "./ball-knob.livwerk.js"
  }
}
```

Ada adds the MIT license text with her copyright notice in `LICENSE`. She checks that the lamp runs on its own, with defaults and with a preset:

```sh
livwerk run . --out out
livwerk run . --var preset=tall --var fins=30 --out out-tall
```

And packs it into an archive:

```sh
bun pm pack
```

That makes `ada-ripple-lamp-1.0.0.tgz`, about one kilobyte.

## Ben installs it

Ben has an empty project with this manifest:

```json file=reading-corner/package.json
{
  "name": "reading-corner",
  "private": true,
  "livwerk": { "entry": "./main.livwerk.js", "out": "./out" }
}
```

He installs the archive Ada sent him. A path to her folder works as well.

```sh
bun add ../../ada/ripple-lamp/ada-ripple-lamp-1.0.0.tgz
```

After reviewing the source, he inspects the lamp. `--describe` loads the module to read its card without building the scene:

```sh
livwerk inspect node_modules/@ada/ripple-lamp/lamp.livwerk.js --describe
```

The output lists six parameters with their ranges, one preset, and one slot called `knob` of type `lamp.knob`.

## Ben makes his own knob

```js file=reading-corner/leaf-knob.livwerk.js
import { both, group, ribbon, rod } from "livwerk"

export const part = {
  name: "Leaf knob",
  provide: "lamp.knob",
  params: { long: { value: 0.045, min: 0.03, max: 0.06, unit: "m" }, green: { value: "#4f8a5b" } },
}

export default ({ long, green }) => {
  const stem = rod("stem", { radius: 0.0025, height: 0.014 }).look({ color: "#8a6a3c", rough: 0.6 })
  const leaves = both((side, s) => ribbon("leaf", { path: [[0, 0.012, 0], [s * long * 0.4, 0.03, 0], [s * long * 0.85, 0.022, 0]], width: [0.004, 0.02, 0.002], thick: 0.0015, up: [0, 1, 0] }).look({ color: green, rough: 0.45 }))
  return group("leaf knob", [stem, leaves])
}
```

## And builds the scene

```js file=reading-corner/main.livwerk.js
import { around, box, cosd, cyl, group, params, rod, sind } from "livwerk"
import RippleLamp from "@ada/ripple-lamp"
import LeafKnob from "./leaf-knob.livwerk.js"

const { width, lamp } = params({
  width: { value: 0.52, min: 0.4, max: 0.8, unit: "m", note: "Table width" },
  lamp: { value: 0.24, min: 0.16, max: 0.4, unit: "m", note: "Lamp height" },
})

const GardenLamp = RippleLamp.derive({ timber: "#d9b98a", lacquer: "#2f4a3c", slots: { knob: LeafKnob } })

const top = cyl("table top", { radius: width / 2, height: 0.026, round: 0.008 }).at([0, 0.5, 0])
const legs = around({ count: 3, radius: "62%" }, (at, i, deg) =>
  rod("table leg", { radius: 0.011, top: 0.016, height: 0.51 })
    .under(top, { ...at, spin: 0, sink: 0.004, lean: { left: -9 * sind(deg), front: -9 * cosd(deg) } }))
group("side table", [top, ...legs], { mat: { color: "#8b5a3a", rough: 0.5 } })

GardenLamp({ height: lamp, wave: 0.62 }).on(top, { left: "20%", back: "18%" })
const book = box("book", { size: [0.13, 0.022, 0.19], round: 0.003 }).look({ color: "#a33d35", rough: 0.7 })
  .on(top, { right: "42%", front: "38%", spin: 24 })
box("small book", { size: [0.105, 0.016, 0.155], round: 0.003 }).look({ color: "#e3d5b8", rough: 0.75 }).on(book, { spin: -14 })
```

`RippleLamp.derive` returns a new lamp factory with other defaults and Ben's knob in the slot. He then calls it with a height, and treats the result like any other piece.

```sh
livwerk run
```

```text
…\reading-corner\livwerk.lock 记下了 @ada/ripple-lamp 1.0.0
23892 面,56 件,0.52 × 0.82 × 0.52 米,1.1 秒
模型 …/reading-corner/out/model.glb
没有毛病
```

The first line says that `livwerk.lock` now records the package. Then 23,892 triangles in 56 pieces, and no problems found.

![A round side table with a green and tan lamp topped by a pair of leaves, and two books](/docs/package-tutorial-1.webp)

Ada's files are untouched. If Ben tries a value she did not allow, he hears about it in her terms. For `GardenLamp({ height: 3 })`:

```text
零件 lamp 的 height(Height of the light) 要 0.14 … 0.42 m,给的是 3
```

"The height of part lamp must be between 0.14 and 0.42 m, but was given 3."

## Ada ships a new version

She fixes something, sets the version to `1.1.0` and sends a new archive. Ben installs it and runs again. Livwerk stops, because the lock file says `1.0.0`. When he has looked at the change, he accepts it:

```sh
livwerk lock @ada/ripple-lamp
```

Commit `package.json`, `bun.lock` and `livwerk.lock`, and everyone who clones the project gets the same lamp.

## Send the result

```sh
livwerk pack main.livwerk.js --out corner.livwerk.zip
```

The bundle holds Ben's two files, the parts of Ada's package he used, her license, and the lock file. Anyone with Livwerk can run it as is.
