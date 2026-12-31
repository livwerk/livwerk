---
title: Parameters
description: Declare what can change, with ranges, choices and presets.
section: core
order: 4
---

`params` turns values into controls. It returns the current values.

```js livwerk
import { around, ball, cosd, params, ribbon, sind, tube } from "livwerk"

const { petals, open, size, color } = params({
  petals: { value: 9, min: 4, max: 16, step: 1, note: "Number of petals" },
  open: { value: 48, min: 10, max: 80, unit: "deg", note: "How far the flower has opened" },
  size: { value: 0.09, min: 0.05, max: 0.16, unit: "m", note: "Petal length" },
  color: { value: "#d8576b", note: "Petal color" },
})

const stem = tube("stem", { path: [[0, 0, 0], [0.012, 0.12, 0], [0, 0.26, 0]], radius: 0.004 }).look({ color: "#4f7f52", rough: 0.6 })
const heart = ball("heart", { radius: [0.016, 0.01, 0.016] }).look({ color: "#e8b04b", rough: 0.8 }).on(stem.tip, { sink: 0.004 })
around({ count: petals }, (at, i, deg) => {
  const p = (out, up) => [out * sind(deg), 0.262 + up, out * cosd(deg)]
  return ribbon("petal", { path: [p(0.008, 0), p(size * 0.55 * sind(open), size * 0.55 * cosd(open) - 0.01), p(size * sind(open + 14), size * cosd(open + 14))], width: [0.012, size * 0.42, size * 0.12], thick: 0.0014, up: [sind(deg) * cosd(open) * -1, 1, cosd(deg) * cosd(open) * -1], through: true })
    .look({ color, rough: 0.55, each: { color: 0.05 } })
})
```

![A pink flower with nine petals on a green stem](/docs/parameters-1.webp)

Each entry has a `value` and may add:

| Key | Use |
| --- | --- |
| `min`, `max` | The allowed range. Give both and you get a slider |
| `step` | `step: 1` with whole numbers makes it an integer |
| `of` | A list of choices: `style: { value: "round", of: ["round", "square"] }` |
| `unit`, `note` | Shown next to the control |
| `role` | For colors and looks in reusable parts. See [Derive and theme](/docs/derive) |

The type follows from the value: number, integer, boolean, `"#rrggbb"` color, text, or a look object such as `{ color: "#8a5a30", rough: 0.6 }`.

`params` rejects values outside the range and says what the range is. That is deliberate: a model that accepts any number will eventually produce nonsense without telling you.

## Set them from outside

In the Playground, drag the controls. On the command line:

```sh
livwerk run flower.livwerk.js --var petals=6 --var open=70 --out out
livwerk vary flower.livwerk.js open=15,45,75 --out variants
```

## Choose good parameters

Expose the decisions someone would want to make, not every number in the file. Derive the rest. In the flower above, petal width follows from petal length, so the flower keeps its proportions at any size.

Test the ends of each range. If the model breaks at `max`, lower `max`.

## Presets

A reusable part can name sets of values:

```js
export const part = {
  name: "Bench",
  params: {
    width: { value: 1.2, min: 0.6, max: 2.4 },
    slats: { value: 5, min: 3, max: 9, step: 1 },
  },
  presets: { narrow: { width: 0.7, slats: 3 } },
}
```

Use them with `bench({ preset: "narrow" })` or `--var preset=narrow`. Values you give next to a preset win over it.

## Fit to a photo

`livwerk fit` adjusts parameters until the outline matches a photo and writes the result back into the script. Mark numbers with `tune("name", { value, min, max })`, then:

```sh
livwerk fit chair.livwerk.js --ref chair.jpg --view az30el10 --out fit
```

`az30el10` is a rough camera direction. Ten or so parameters that affect the silhouette work best. This one is desktop only.
