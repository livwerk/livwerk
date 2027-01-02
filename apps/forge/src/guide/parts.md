<!-- part; reuse something I made -->
# Parts

```
const { width } = params({ width: { value: 0.5, min: 0.3, max: 0.9 } })
import bracket from "part:shelf-bracket"
bracket({ reach: 0.16 }).on(board)
bracket.derive({ reach: 0.3 }).theme({ hardware: "#d3a55b" })
```

`part:name` is `parts/name.livwerk.js` beside the script. Read a part's options with `livwerk inspect <file> --describe`, not its source.

## parameters: adjustable values, comparing variants
<!-- parameters; param; variable; vary; adjustable size; let the user change a value; compare versions -->

`params({ name: { value, min, max, step, of, unit, note } })` returns the current values.

- `value` sets the type: number, boolean, text, `"#rrggbb"` color or look object.
- `step: 1` with whole numbers: integer. `of: ["round", "square"]`: choice. Out of range is an error.
- Expose decisions, derive the other numbers, then test the extremes:

```sh
livwerk run chair.livwerk.js --var width=0.6 --var style=round --out out
livwerk vary chair.livwerk.js width=0.4,0.5,0.6 --out variants   # one picture comparing them
```

## files: several files, reusable parts
<!-- project; script; split into files; several files; reusable part -->

`livwerk run <folder>` starts from `main.livwerk.js`. Component files build one thing around its own origin and return it; only the main file places things.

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

- The default export is a function of the parameters. The `part` card adds checked options, presets and caching.
- `./file.livwerk.js` imports work too.
- `spots` names places for others: `.on(piece.spot("seat"))`, `.pin(x, { by: "seat" })`.

## derive: variations of an imported part
<!-- derive; change somebody's example; change an example; variation; recolor a part -->

`derive` changes defaults, `theme` changes colors by `role`. Both return a new factory; the original and its limits stay.

```js file=derived.livwerk.js
import bracket from "part:shelf-bracket"

const Long = bracket.derive({ reach: 0.3 }).theme({ hardware: "#d3a55b" })
Long()
Long({ reach: 0.15 }).at([0.1, 0, 0])
```

## goals: ask for a result, get the parameters
<!-- goals; it must be exactly this wide inside -->

```js
goals: { drawerWidth: { by: "width", note: "Clear width inside" } }          // on the card
return group("chest", list).measure("drawerWidth", left.right, right.left)   // real faces
```

```
Chest({ goals: { drawerWidth: { min: 0.4 } } })     also { max }, { min, max } or an exact number
Chest.solve({ drawerWidth: 0.5 })                   { params: { width: 0.564 }, reached }
chest.update({ goals: { drawerWidth: { min: 0.6 } } }); chest.measure("drawerWidth")
```

Each `by` parameter is tried in order, within its range and steps. Out of reach: the error gives the closest value and the parameter that stops it.

## slots: let others swap a piece
<!-- slots; swap the knob; exchangeable piece -->

On the card: `slots: { knob: { type: "lamp.knob", note: "Up to 40 mm across" } }`. Replacements arrive as the second argument:

```js
export default ({ height }, { knob: Knob = BallKnob }) => { … }
```

- Swap: `Lamp.derive({ slots: { knob: LeafKnob } })`. The replacement's card must say `provide: "lamp.knob"`.
- Mounting holes, swapping placed parts, upgrades: `help interfaces`.
- Adjust the piece in a slot: `Lamp.derive({ size: 0.02 }, { slot: "knob" })`.
