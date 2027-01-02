<!-- interface; parts that fit each other -->
# Interfaces: parts that fit, swap and upgrade

```
drawer.socket("pull", { at: front.front, pitch: 0.128 })   two screw holes 128 mm apart
handle.connect(drawer.socket("pull"))                      refused unless the holes match
chest.opened({ "drawer#2": 0.6 })                          current state, apart from the design
chest.inner("pull 2").replace(CupPull)                     new part, same place, color and state
chest.update({ width: 1.2 })                               new size, changes kept
chest.physics({ density: 650, friction: 0.5 })             what simulations and the GLB read
upgrade(chests, ChestV2)                                   all or none
```

## mount: several mounting holes
<!-- mount; sockets; screw holes; attach a handle -->

Both sides declare their holes; the real distances are compared, including `.grow`. Nothing is scaled or redrilled.

```js
import { box, cyl, group, mm, rod } from "livwerk"

const span = mm(128)
const front = box("front", { size: [0.4, 0.2, 0.018], mat: { color: "#a9764a", rough: 0.5 } })
front.socket("pull", { at: front.front, pitch: span, bore: mm(4.5) })

const bar = rod("bar", { radius: mm(5), height: span + mm(30) }).lay("left").center([0, 0, mm(30)])
const posts = [-1, 1].map((s) => cyl("post", { radius: mm(4), height: mm(30) }).lay("front").center([(s * span) / 2, 0, mm(15)]))
group("pull", [bar, ...posts], { mat: { color: "#d2a361", metal: 1, rough: 0.3 } })
  .socket("plug", { holes: [-1, 1].map((s) => [(s * span) / 2, 0, 0]), facing: "back", bore: mm(4) })
  .connect(front.socket("pull"))
```

- `pitch` with `at`: two holes; `along: "up"` for a vertical pair. `holes`: any positions, also `plate.holes()`.
- `bore`: hole or screw diameter, `play`: allowed deviation. All in meters.
- The part being attached names its side `plug`; otherwise `.connect(socket, { by: "name" })`.

## opened: doors and drawers, current state
<!-- start with the door open -->

A share of the travel, so it survives a new size: 0 closed, 1 fully open.

```
chest.opened()                       { "drawer#1": 0, door: 0.25 }
chest.opened(1)                      everything
chest.opened("drawer", 0.5)          all drawers; "drawer#2" for one
chest.pose({ door: 35 })             the same in degrees or meters
chest.joints()                       current degrees and meters
```

## replace: swap, resize, upgrade in place
<!-- replace; upgrade; swap a placed part -->

```
import CupPull from "./cup-pull.livwerk.js"

chest.inner("pull 2").look({ color: "#b3282d" }).replace(CupPull)
chest.update({ width: 1.2, slots: { handle: CupPull } })
upgrade(scene.select({ part: "chest" }), ChestV2)
chest.changes()                      part, parameters, changes and open joints as data
```

- Kept: position, looks, moves and every other change made after the part was created, and open joints. Pieces resting on the part stay on it.
- A change whose target no longer exists stops the replacement and nothing is altered. Name the counterpart with `{ map: { "shelf#3": "shelf#2" } }`, or `null` to drop it.
- `upgrade` also refuses when a parameter you set is gone. `replace` warns, because another handle may have other parameters.
- Replace before `go`, `render` and boolean cuts.

## weight: mass, friction, bounce
<!-- mass of a piece; how heavy -->

```
handle.physics({ mass: 0.12 })                        kilograms at natural size
chest.physics({ density: 650, friction: 0.5, bounce: 0.1 })
chest.physics()                                       { mass, density, friction, bounce, from }
export const part = { name: "Chest", physics: { density: 650 }, params: { … } }
```

- The nearest setting wins: a handle with its own mass inside a chest with a density. `.grow(2)` makes mass 8 times larger.
- Undeclared parts are estimated from volume and material: wood 650 kg/m³, stone 2600, metal 7850, other 900. `from: "material"` marks an estimate. friction 0.6 and bounce 0 by default.
