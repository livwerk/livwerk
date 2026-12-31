---
title: Parts and files
description: Split a model into modules, and write parts worth reusing.
section: core
order: 5
---

Livwerk scripts are ES modules. Each file imports the names it uses from the built-in `"livwerk"` module. Importing `params` in the main file does not make it available in the frame or shade file. Relative imports bring in your own components.

## One model, one folder

```js file=main.livwerk.js
import { params } from "livwerk"
import frame from "./frame.livwerk.js"
import shade from "./shade.livwerk.js"

const P = params({
  width: { value: 0.3, min: 0.2, max: 0.5, unit: "m" },
  height: { value: 0.5, min: 0.3, max: 0.8, unit: "m" },
})
shade(P).pin(frame(P).spot("top"), { by: [0, 0, 0] })
```

```js file=frame.livwerk.js
import { cyl, group, rod } from "livwerk"

export default ({ width, height }) => {
  const foot = cyl("foot", { radius: width * 0.4, height: 0.02 })
  const stem = rod("stem", { radius: 0.01, height }).on(foot)
  return group("frame", [foot, stem], {
    mat: { color: "#2b3a42", metal: 0.5, rough: 0.4 },
    spots: { top: stem.tip },
  })
}
```

```js file=shade.livwerk.js
import { lathe } from "livwerk"

export default ({ width }) => lathe("shade", { profile: [
  { radius: 0, height: 0 }, { radius: width * 0.28, height: 0 }, { radius: width * 0.48, height: -0.16 },
  { radius: width * 0.5, height: -0.16 }, { radius: width * 0.3, height: 0.004 }, { radius: 0, height: 0.004 },
] }).look({ color: "#ead9bd", rough: 0.8 })
```

The shade is modeled around its own origin, which is where it rests on the stem. The frame publishes that place as a spot called `top`, and `pin` brings the two together.

A component file builds one thing and returns it. It does not place it, because only the file that assembles the scene knows where things go. Parameters are declared once, in `main.livwerk.js`, and passed down.

Point `livwerk run` at the folder and it starts from `main.livwerk.js`:

```sh
livwerk run lamp/
```

Without `--out`, a folder run writes to `lamp/out`.

## Reusable parts

A file becomes a part when it also exports a `part` card:

```js file=parts/shelf-bracket.livwerk.js
import { box, group, look, tube } from "livwerk"

export const part = {
  name: "Shelf bracket",
  note: "Screws to a wall and carries one end of a shelf",
  params: {
    reach: { value: 0.2, min: 0.1, max: 0.35, unit: "m" },
    metal: { value: "#2b3a42", role: "hardware" },
  },
  presets: { deep: { reach: 0.3 } },
}

export default ({ reach, metal }) => {
  const mat = look({ color: metal, metal: 0.7, rough: 0.4 })
  const plate = box("plate", { size: [0.04, reach * 0.8, 0.006], mat })
  const arm = box("arm", { size: [0.03, 0.008, reach], mat }).at([0, reach * 0.8 - 0.008, reach / 2])
  const brace = tube("brace", { path: [[0, 0.02, 0.003], [0, reach * 0.8 - 0.012, reach * 0.8]], radius: 0.006, mat, through: true })
  return group("bracket", [plate, arm, brace], { spots: { seat: arm.top } })
}
```

Import it with a path, or by name with `part:`. In a model that already defines `board`, add:

```js
import bracket from "part:shelf-bracket"

const one = bracket({ reach: 0.25 })
board.on(one.spot("seat"))
```

`part:name` looks in the `parts/` folder next to your script, then in any folder given by `--parts` or the `LIVWERK_PARTS` environment variable. File names are lowercase with dashes.

The card pays for itself. Options are checked against it, typos are reported with the list of valid names, and parts that have not changed are taken from the cache on the next run. You can also run a part directly, without writing a scene for it:

```sh
livwerk run parts/shelf-bracket.livwerk.js --var reach=0.3 --out out
```

## Other modules

- Plain `.js` files work for helper functions.
- `import data from "./points.json"` gives you the parsed data.
- TypeScript files, `.livwerk.ts`, run on the desktop if `bun` is installed.
- npm libraries that only compute, such as noise or triangulation, can be imported after `bun add`. Libraries that touch the disk, the network or Node APIs are refused.
- `Math.random` and `Date` are not available, since the same source must give the same model. Import `rand` from `"livwerk"` and use `rand(n)`: the same `n` always returns the same number.

To share parts between projects or people, make a [package](/docs/packages).
