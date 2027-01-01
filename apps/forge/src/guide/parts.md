# Parts: files, parameters, variations

## Parameters

`params({ name: { value, min, max, step, of, unit, note } })` returns the current values. The type follows from `value`: number, boolean, text, `"#rrggbb"` color or look object. `step: 1` with whole numbers makes an integer; `of: ["round", "square"]` a choice. Values outside the range are errors.

Expose decisions, not every number, and derive the rest. Then test the extremes:

```sh
livwerk run chair.livwerk.js --var width=0.6 --var style=round --out out
livwerk vary chair.livwerk.js width=0.4,0.5,0.6 --out variants
```

`vary` writes one picture comparing the values.

## Several files

Point `livwerk run` at a folder and it starts from `main.livwerk.js`. Component files build one thing around its own origin and return it; only the main file places things.

```js file=main.livwerk.js
import { box, params } from "livwerk"
import bracket from "part:shelf-bracket"

const { length } = params({ length: { value: 0.6, min: 0.3, max: 1.2, unit: "m" } })
const board = box("board", { size: [length, 0.02, 0.2], mat: { color: "#b98a5a", rough: 0.5 } }).at([0, 0.3, 0.1])
for (const s of [1, -1]) bracket({ reach: 0.16 }).pin([s * length * 0.35, 0.3, 0], { by: "seat" })
```

```js file=parts/shelf-bracket.livwerk.js
import { box, group, look } from "livwerk"

export const part = {
  name: "Shelf bracket",
  provide: "shelf.bracket",
  params: {
    reach: { value: 0.2, min: 0.1, max: 0.35, unit: "m" },
    metal: { value: "#2b3a42", role: "hardware" },
  },
  presets: { deep: { reach: 0.3 } },
}

export default ({ reach, metal }) => {
  const mat = look({ color: metal, metal: 0.7, rough: 0.4 })
  const arm = box("arm", { size: [0.03, 0.008, reach] }).center([0, -0.004, reach / 2])
  const plate = box("plate", { size: [0.04, reach * 0.8, 0.006] }).center([0, -reach * 0.4, 0.003])
  return group("bracket", [plate, arm], { mat, spots: { seat: [0, 0, 0] } })
}
```

- The default export is a function of the parameters. The exported `part` card makes it a reusable part with checked options, presets and caching.
- `part:name` looks in `parts/` beside the script; `./file.livwerk.js` works too.
- `spots` names places others can use: `.on(piece.spot("seat"))`, `.pin(x, { by: "seat" })`.
- `livwerk inspect parts/shelf-bracket.livwerk.js --describe` lists parameters, presets and slots without building it. Read that instead of the source.

## Derive a variation

An imported part is a factory. `derive` changes its defaults and `theme` its colors by `role`. Both return a new factory and leave the original alone, limits included.

```js file=derived.livwerk.js
import bracket from "part:shelf-bracket"

const Long = bracket.derive({ reach: 0.3 }).theme({ hardware: "#d3a55b" })
Long()
Long({ reach: 0.15 }).at([0.1, 0, 0])
```

## Slots: let others swap a piece

Declare `slots: { knob: { type: "lamp.knob", note: "Up to 40 mm across" } }` on the card and take replacements as the second argument, with a default:

```js
export default ({ height }, { knob: Knob = BallKnob }) => { … }
```

Use it with `Lamp.derive({ slots: { knob: LeafKnob } })`. The replacement must be a part whose card says `provide: "lamp.knob"`. To adjust a piece already in a slot: `Lamp.derive({ size: 0.02 }, { slot: "knob" })`.

More: packages.
