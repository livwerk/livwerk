<!-- state; states; button; click; interactive; switch a lamp on; open on click -->
# Interaction: doors, drawers, buttons, clicks and states

One description for the film, the web viewer and the GLB (`scenes[0].extras.livwerk.interact`): joints with axis and range, what each click does, named states.

```js
import { ball, box, cyl } from "livwerk"

const oak = { color: "#a9764a", rough: 0.55 }
const body = box("body", { size: [0.5, 0.4, 0.35], mat: oak })
const drawer = box("drawer", { size: [0.46, 0.14, 0.018], mat: oak }).against(body.front, { up: 0.1 }).rail("front", [0, 0.25])
const lamp = ball("lamp", { radius: 0.05, mat: { color: "#ffffff", glow: { color: "#ffcc88", power: 4 } } }).on(body, { left: 0.12 })
cyl("button", { radius: 0.015, height: 0.008, mat: { color: "#b3282d" } }).on(body, { right: 0.12, sink: 0 })
  .button(0.003, "down")
  .onClick(() => { drawer.toggle(); lamp.toggle() })
```

- Every `.hinge` and `.rail` opens and closes on a click without further code.
- `.button(travel, direction)` goes in and springs back. `.onClick` says what it does.
- `.toggle()`: named states first, else open or close, else switch the glowing material.
- Starting position: `help interfaces opened`.

States move several pieces at once:

```
gift.state("open", { Lid: { up: 0.15, spin: 20 } }).state("closed", { Lid: { up: 0 } })
gift.onClick(() => gift.toggle("open", "closed"))
```

Pose: left right up down front back spin lean grow glow hide.
Game engines read the same joints as KHR_physics_rigid_bodies, with mass, friction and bounce from `.physics`.
