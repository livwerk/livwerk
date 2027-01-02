<!-- of; made of; real materials; weight; heavy; soft -->
# Matter: say what a part is made of

mat is a look. of is the real thing, with weight, softness and grip.

```js
import { attach, box, cloth, cyl, film, fluid, go, lathe, limb, mat, release, shot } from "livwerk"

const table = box("table", { size: [1.1, 0.03, 0.6], of: "walnut" }).at([0, -0.03, 0])
const glass = lathe("glass", { profile: [[0, 0], [0.027, 0], [0.033, 0.1], [0.0312, 0.1], [0.0255, 0.006], [0, 0.006]], of: "glass" }).on(table)
const arm = limb("arm", { path: [[0.3, 0.085, 0], [0.05, 0.085, 0]], radius: 0.006, of: "brass" })
cyl("pad", { radius: 0.09, height: 0.06, of: "jelly" }).center([-0.3, 0.03, 0])
const ingot = box("ingot", { size: 0.05, of: "steel", mat: mat.gold() }).center([-0.3, 0.25, 0])
const flag = cloth("flag", { size: [0.3, 0.2], of: "silk" }).lay("front").center([0.3, 0.3, -0.2])
attach(flag.left, cyl("pole", { radius: 0.006, height: 0.42, of: "steel" }).center([0.456, 0.21, -0.2]))
fluid(glass, { of: "tea", fill: 0.8 })
release(glass)
go(arm, { at: 0.3, for: 0.25, to: { right: 0.16 } })
release(ingot, { at: { hit: [arm, glass] } })
film({ size: [640, 360] })
shot(1.5, { look: [-0.05, 0.11, 0], eye: [-0.1, 0.32, 1], lens: 46 })
```

## moves: what moves by itself
<!-- release; attach; drop; fall; falling; let go; throw; something falls down; start to fall when it is hit -->

Cloth, ropes, soft parts and liquids follow physics from second 0. Hard parts stay, block others, and move only after release.
1. While go or keys runs, the animation holds the part. Afterwards a hard part stays, a soft one is free.
2. release(part, { at, push: { left: 1 }, turn: { left: 90 } }) lets go of the animation and of what the part was attached to. m/s; degrees per second, the top tips left. Joints stay.
3. attach(cup, hand, { since: 1, until: 3 }): until works like release.
at, since and until take seconds or a contact: { hit: [ball, floor] }. A part let go by its own contact takes the blow: release(bottle, { at: { hit: [ball, bottle] } }).
Cloth and soft parts are held by a whole side, attach(flag.left, pole), or a spot, attach(sheet.top.along(0.3), rail). along runs from 0 to 1 toward left, or toward front. rope.along(0.3) is a spot on a rope, which does not feel the weight. attach keeps the distance; snap: true pulls the part close.

## hands: push, grab, let go
<!-- grab; push; pick up; carry; knock over; hit; ball rolls down a slope; ramp; tilted ramp; slope; knock over bottles; tip over; topple; domino; hit something and then it falls -->

```js
import { attach, box, film, go, lathe, limb, release, shot } from "livwerk"

box("floor", { size: [1.4, 0.05, 1], of: "oak" }).at([0, -0.05, 0])
const table = box("table", { size: [0.6, 0.3, 0.3], of: "walnut" }).at([0.2, 0, 0])
const cup = (name) => lathe(name, { profile: [[0, 0], [0.03, 0], [0.037, 0.1], [0.033, 0.1], [0.027, 0.006], [0, 0.006]], of: "ceramic" })
const pushed = cup("pushed").on(table, { right: 0.2 }), lifted = cup("lifted").on(table, { left: 0.2 })
const arm = limb("arm", { path: [[0.25, 0.36, 0], [0.06, 0.35, 0]], radius: 0.02, of: "wood" })
const hand = limb("hand", { path: [[0.4, 0.75, 0], [0.4, 0.41, 0]], radius: 0.015, of: "wood" })
release(pushed)
go(arm, { at: 0.3, for: 0.8, to: { right: 0.16 } })
go(hand, { at: 0.5, for: 0.8, to: { left: 0.25 } })
attach(lifted, hand, { since: 0.5, until: 1.5 })
film({ size: [640, 360] })
shot(2.4, { look: [0.2, 0.2, 0], eye: [0.1, 0.7, 1.5], lens: 38 })
```
What should be pushed or tip over is released from the start: release([bottle, can]). Until then it is a fixed obstacle. What moves others by go or keys never gives way.
A ramp is a plate with a triangular outline, or a box with lean: { right: 20 }, which is lower on the right. A released ball rolls down by itself.

## names: materials, and how to change one
<!-- bounce; bouncy; slippery; breaks; shatter; fragile; density; names of materials -->

of: "oak", or only what differs: of: { like: "pine", density: 240, color: "#c9975c" }. mat beside of changes only the look: { of: "rubber", mat: mat.gold() }.
Hard: wood oak walnut maple pine cherry mahogany teak ash birch ebony cork stone marble granite concrete terrazzo terracotta ceramic glass frostedGlass gem pearl steel chrome carPaint gold silver brass copper plastic rubber bone wax ice
Soft: foam jelly flesh. Cloth, firm on any other shape: cotton linen denim wool silk satin velvet leather suede paper leaf. Rope: hemp
Liquid, for pour, splash and fluid: water tea wine juice milk soap oil honey chocolate paint ink glue

  density    kg/m³: cork 240, water 1000, steel 7850
  soft       stone 0, jelly 0.7; cloth: canvas 0.2, silk 0.9. From 0.4 a solid is soft and needs no release. Balls roll off jelly
  grip       ice 0.03, wood 0.4, rubber 0.9          bounce   share of the speed it keeps: wood 0.3, rubber 0.8
  breaks     m/s of the hit that shatters it: glass 2. Released closed solids only
  soak       water it holds, times its weight: glass 0, towel 4. Above 0 it gets dark and wet where liquid lands
  thin       cloth thickness in meters               viscosity, tension   liquids, help liquids

wet: 0.7 beside of starts a part wet. Tearing, melting and burning are not part of it yet. Small things in water: fluid(tank, { fine: 2 }).
