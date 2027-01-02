---
title: Mechanisms
description: Assemble parts with rules, then move the joints.
section: advanced
order: 4
---

`assemble` takes a list of pieces and a list of rules. The first piece stays put. Livwerk solves for the rest.

```js livwerk
import { assemble, cyl, group, look, params, rod, torus, tube } from "livwerk"

const { swing, lift } = params({
  swing: { value: 35, min: -80, max: 80, unit: "deg", note: "Turn the post" },
  lift: { value: 24, min: -10, max: 60, unit: "deg", note: "Raise the boom" },
})
const yellow = look({ color: "#e0a52e", rough: 0.45, coat: 0.3 })
const dark = look({ color: "#2b3136", metal: 0.6, rough: 0.45 })

const base = cyl("base", { radius: 0.12, height: 0.03, round: 0.006, mat: dark })
const mast = rod("mast", { radius: 0.02, height: 0.26, mat: yellow })
const pin = cyl("pin", { radius: 0.022, height: 0.03, mat: dark }).lay("front").center([0, 0.26, 0.03])
const tower = group("tower", [mast, pin])
const eye = cyl("eye", { radius: 0.022, height: 0.024, mat: dark }).lay("front").center([0, 0, 0])
const arm = tube("arm", { path: [eye, [-0.3, 0, 0]], radius: [0.011, 0.008], mat: yellow })
const hook = torus("hook", { radius: 0.018, tube: 0.004, mat: dark }).lay("front").center([-0.3, -0.026, 0])
const boom = group("boom", [eye, arm, hook])

const crane = assemble("crane", [base, tower, boom], [
  { hinge: [mast.axis, base.axis], seat: [mast.bottom, base.top], name: "swing", range: [-80, 80], value: swing },
  { hinge: [eye.axis, pin.axis], seat: [eye.root, pin.tip], name: "lift", range: [-60, 10], value: -lift },
])
```

![A small yellow crane with its boom raised](/docs/mechanisms-1.webp)

## Rules

| Rule | Meaning |
| --- | --- |
| `mate: [a.bottom, b.top]` | Faces touch. `gap` keeps a distance |
| `align: [a, b]` | Same plane, line or point |
| `coaxial: [bolt, plate.hole("hole#3")]` | Same axis |
| `pin: [p, q]` | Point on point |
| `distance`, `angle` | With `value` |
| `tangent: [a, b]` | Round against flat or round |
| `even: [shelves…], between: [a, b]` | Equal spacing |
| `hinge: [moving, fixed]` | Rotates around an axis |
| `rail: [moving, fixed]` | Slides |
| `gear: ["big", "small"], ratio: -2.5` | Links two joints |
| `fit: [window, wall.hole("opening")]` | Fills an opening, with `gap` |

Give a hinge a `seat` to fix its position along the axis. Without one it can still slide.

Axes come from round pieces (`piece.axis`), holes (`piece.hole("name")`) and edges (`piece.edge("left", "back")`).

If rules contradict each other, Livwerk lists the ones that clash and how far off each is.

`fit` also accepts a function. It receives the opening's width, height and depth, so a window is built to size. The [chest of drawers](/playground?example=drawer-chest) does this for every drawer. The house in the [workshop example](/playground?example=workshop), in `packages/workshop/house.livwerk.js`, uses `roof` to cover its walls.

## Move it

Append this to the crane example. `crane` is the assembly and `hook` is the piece at the end of its boom.

```js
import { scene } from "livwerk"

crane.pose({ swing: 60 })
crane.drag(hook, [0.2, 0.4, 0.1])
scene.sweep(crane)
```

`pose` sets joints by name. `drag` pulls one spot to a point and works out the angles. `sweep` moves every joint through its range and reports the first collision and the angle where it happens.

## Simple joints on a part

A door does not need an assembly:

```js
door.against(body.front).hinge("left", [0, 100])
drawer.against(body.front).rail("front", [0, 0.35])
knob.pin(door.front).collide(false)
```

Pieces attached to the door move with it. `{ value: 40 }` as a third argument sets the starting position.

Models with joints export rigid bodies, joints and collision shapes in the GLB, using the KHR physics extensions. A game engine that reads those extensions gets a working door.
