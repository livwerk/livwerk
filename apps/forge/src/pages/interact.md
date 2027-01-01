# Interaction: states and clicks in a web viewer

Stored in the GLB for the Livwerk viewer; other viewers show the model without them.

```js
import { box, group } from "livwerk"

const body = box("Box", { size: [0.2, 0.12, 0.2] })
const lid = box("Lid", { size: [0.21, 0.03, 0.21] }).on(body, { sink: 0 })
const gift = group("gift", [body, lid], { mat: { color: "#b70e32", rough: 0.5 } })
gift.state("open", { Lid: { up: 0.15, spin: 20 } }).state("closed", { Lid: { up: 0 } })
gift.onClick(() => gift.toggle("open", "closed"))
```

Pose: left right up down front back spin lean grow glow hide. toggle() without names switches glowing materials.
Doors and drawers a game engine should move: help joints hinge.
