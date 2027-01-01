# Joints and assemblies

## A door or drawer

For a piece mounted on a front face, one call is enough. `hinge(side, [min, max])` puts the axis on the left, right, top or bottom edge of that piece's front; positive degrees open it toward the front. `rail(direction, [min, max])` slides, in meters.

```js
import { ball, box, look } from "livwerk"

const oak = look({ color: "#a9764a", rough: 0.55 })
const body = box("body", { size: [0.5, 0.6, 0.35], mat: oak })
const door = box("door", { size: [0.46, 0.3, 0.018], mat: { color: "#2f5d50", rough: 0.4 } })
  .against(body.front, { down: 0.12 }).hinge("left", [0, 100])
ball("knob", { radius: 0.012, mat: { color: "#d3a55b", metal: 1, rough: 0.3 } }).on(door.front.slide({ right: "80%" }))
box("drawer", { size: [0.46, 0.14, 0.018], mat: { color: "#2f5d50", rough: 0.4 } })
  .against(body.front, { up: 0.16 }).rail("front", [0, 0.25])
```

Pieces placed on the door move with it. To show it open, add a start value, `.hinge("left", [0, 100], { value: 35 })`, and `float: true` in the placement, because an open door barely touches its body. The GLB carries the joints and collision shapes (KHR physics extensions). `.collide(false)` leaves a piece out.

## Assemble by rules

`assemble(name, pieces, rules)` keeps the first piece still and solves for the others. Each rule reads `[moving, fixed]`. A lid with its hinge at the back:

```js
import { assemble, box, look } from "livwerk"

const red = look({ color: "#b3282d", rough: 0.4 })
const body = box("body", { size: [0.42, 0.16, 0.2], mat: red })
body.subtract(box("cavity", { size: [0.41, 0.2, 0.19] }).at([0, 0.005, 0]))
const lid = box("lid", { size: [0.42, 0.02, 0.2], mat: red, float: true })
assemble("chest", [body, lid], [
  { hinge: [lid.edge("bottom", "back"), body.edge("top", "back")], name: "lid", range: [-110, 0], value: -70 },
])
```

The sign of an angle depends on the axis. Look at the picture; if the piece turns into the body, negate `range` and `value`. Round axes, with `seat` to fix the position along them:

```js
import { assemble, cyl, group, look, params, rod, tube } from "livwerk"

const { swing, lift } = params({
  swing: { value: 35, min: -80, max: 80, note: "Turn the mast" },
  lift: { value: 24, min: -10, max: 60, note: "Raise the boom" },
})
const yellow = look({ color: "#e0a52e", rough: 0.45 })
const dark = look({ color: "#2b3136", metal: 0.6, rough: 0.45 })
const base = cyl("base", { radius: 0.12, height: 0.03, mat: dark })
const mast = rod("mast", { radius: 0.02, height: 0.26, mat: yellow })
const pin = cyl("pin", { radius: 0.022, height: 0.03, mat: dark }).lay("front").center([0, 0.26, 0.03])
const tower = group("tower", [mast, pin])
const eye = cyl("eye", { radius: 0.022, height: 0.024, mat: dark }).lay("front").center([0, 0, 0])
const boom = group("boom", [eye, tube("arm", { path: [eye, [-0.3, 0, 0]], radius: 0.01, mat: yellow })])

const crane = assemble("crane", [base, tower, boom], [
  { hinge: [mast.axis, base.axis], seat: [mast.bottom, base.top], name: "swing", range: [-80, 80], value: swing },
  { hinge: [eye.axis, pin.axis], seat: [eye.root, pin.tip], name: "lift", range: [-60, 10], value: -lift },
])
```

| Rule | Meaning |
| --- | --- |
| `mate: [a.bottom, b.top]` | Faces touch; `gap` keeps a distance |
| `coaxial: [bolt, plate.hole("bolt hole#3")]` | Same axis |
| `align`, `pin` | Same plane or line; point on point |
| `distance`, `angle` | With `value` |
| `hinge`, `rail` | One free movement, with `name`, `range`, `value` |
| `gear: ["big", "small"], ratio: -2.5` | Links two named joints |
| `fit: [window, wall.hole("opening")]` | Fills a cut opening. A function `({ width, height, depth }) => piece` is built to size |

- Axes come from `piece.axis` on round pieces, `piece.hole("name")` and `piece.edge("left", "back")`.
- `seat` fixes a hinge along its axis; without it the piece can still slide.
- After `.lay("front")`, the ends of a cylinder are `.tip` and `.root`.
- Build each moving group around its own origin and do not place it: the rules do.
- Contradicting rules are reported with the distance each one misses by.

## Pose and test

`crane.pose({ swing: 60 })` sets joints, `crane.drag(piece, [x, y, z])` pulls a point to a target and solves the angles. `livwerk ask model.livwerk.js sweep crane` moves every joint through its range and reports the first collision.
