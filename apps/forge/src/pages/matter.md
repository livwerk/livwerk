# Matter: say what a part is made of

mat is a look. of is the real thing, with weight, softness and grip.

```js
import { attach, box, cloth, cyl, film, fluid, go, lathe, limb, mat, release, shot } from "livwerk"

const table = box("table", { size: [1.1, 0.03, 0.6], of: "walnut" }).at([0, -0.03, 0])
const glass = lathe("glass", { profile: [[0, 0], [0.027, 0], [0.033, 0.1], [0.0312, 0.1], [0.0255, 0.006], [0, 0.006]], of: "glass" }).on(table)
const arm = limb("arm", { path: [[0.3, 0.085, 0], [0.05, 0.085, 0]], radius: 0.006, of: "brass" })
cyl("pad", { radius: 0.09, height: 0.06, of: { like: "jelly", color: "#e0432f" } }).center([-0.3, 0.03, 0])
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

Cloth, ropes, soft parts and liquids follow physics from second 0. Hard parts stay, block others, and move only after release.
1. While go or keys runs, the animation holds the part. Afterwards a hard part stays, a soft one is free.
2. release(part, { at, push: { left: 1 }, turn: { left: 90 } }) lets go of the animation and of what the part was attached to. m/s; degrees per second, the top tips left. Joints stay.
3. attach(cup, hand, { since: 1, until: 3 }): until works like release.
at, since and until take seconds or a contact: { hit: [ball, floor] }.
Cloth and soft parts are held by an edge or a spot on it: attach(flag.left, pole), attach(sheet.top.along(0.3), rail). along runs from 0 to 1, toward left, or toward front on a side edge. rope.along(0.3) is a spot on a rope; the rope does not feel the weight yet.

## names: materials, and how to change one

of: "oak", or only what differs: of: { like: "pine", density: 240, color: "#c9975c" }. mat beside of changes only the look: { of: "rubber", mat: mat.gold() }.
Hard: wood oak walnut maple pine cherry mahogany teak ash birch ebony cork stone marble granite concrete terrazzo terracotta ceramic glass frostedGlass gem pearl steel chrome carPaint gold silver brass copper plastic bone wax ice
Soft: rubber foam jelly flesh. Cloth: cotton linen denim wool silk satin velvet leather suede paper leaf. Rope: hemp
Liquid, for pour, splash and fluid: water tea wine juice milk soap oil honey chocolate paint ink glue

  density    kg/m³: cork 240, water 1000, steel 7850
  soft       stone 0, eraser 0.3, jelly 0.7; cloth: canvas 0.2, silk 0.9. From 0.2 a solid is soft; bounce says how much of a fall it gives back. Balls roll off jelly, flat things stay
  grip       ice 0.03, wood 0.4, rubber 0.9          bounce   clay 0, a bouncy ball 0.9
  breaks     m/s of the hit that shatters it: glass 2. Released closed solids only
  soak       water it holds, times its weight: glass 0, towel 4. Above 0 it gets dark and wet where liquid lands
  thin       cloth thickness in meters               viscosity, tension   liquids, help liquids

wet: 0.7 beside of starts a part wet. Strong bounces, tearing, melting and burning are not part of it yet; help physics has spring and break.
