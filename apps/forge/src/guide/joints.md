<!-- joint; moving parts -->
# Joints

```
door.against(body.front).hinge("left", [0, 100])
drawer.against(body.front).rail("front", [0, 0.25])
```

Hinge angles in degrees, rail travel in meters. Attached pieces follow. Start open: `{ value: 35 }` as third argument.

## hinge: doors and drawers
<!-- door; doors; lid; drawer; drawers; game; open and close -->

```
.hinge(side, [min, max], { value })   side: left | right | top | bottom edge of the piece's front. Positive opens toward the front
.rail(direction, [min, max])          meters
```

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

- Place the knob on the door and it moves with the door.
- Open or close later: `door.opened(0.4)`, `chest.opened({ drawer: 1 })`. Push buttons and clicks: `help interact`.
- The GLB carries joints and collision shapes (KHR physics). `.collide(false)` leaves a piece out.

## assemble: constraints, lids, gears
<!-- kit assemble; mechanisms; mechanism; fit parts exactly; lid on a chest -->

`assemble(name, pieces, rules)` keeps the first piece still and solves the rest. A rule reads `[moving, fixed]`.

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

```
mate: [a.bottom, b.top]           faces touch; gap keeps a distance
coaxial: [bolt, plate.hole("bolt hole#3")]
align | pin: [a, b]               same plane or line | point on point
distance | angle: [a, b], value
hinge | rail: [a, b], name, range, value
gear: ["big", "small"], ratio: -2.5    links two named joints
fit: [window, wall.hole("opening")]    or a function ({ width, height, depth }) => piece, built to size
```

- Axes: `piece.axis` on round pieces, `piece.hole("name")`, `piece.edge("left", "back")`.
- The sign of an angle depends on the axis. If the piece turns into the body, negate `range` and `value`.
- Conflicting rules are reported with the distance each misses by.

## axes: masts, booms, round pivots
<!-- crane; robot arm; boom -->

- `seat` fixes a hinge along its axis; without it the piece can slide.
- After `.lay("front")` a cylinder's ends are `.tip` and `.root`.
- Build each moving group around its own origin and do not place it: the rules do.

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

## pose: movement and collision
<!-- does it collide when it turns -->

```
crane.pose({ swing: 60 })           set joints
crane.drag(piece, [x, y, z])        pull a point to a target, solve the angles
livwerk ask model.livwerk.js sweep crane   every joint through its range; first collision
```
