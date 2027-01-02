<!-- relations; check structure; everything follows a change; engineering -->
# Design: change one value, everything tied to it follows

Places like lid.top, frame.inside, corners(top.bottom) and paths stay connected. Change a size later and every piece placed by them moves and resizes; nothing else is rebuilt.

```js
import { board, frame, furniture, mm, scene } from "livwerk"

const Panel = board.define({ thick: mm(18), mat: { color: "#b58a5a", rough: 0.6 } })
const cabinet = frame("case", { size: [0.8, 0.7, 0.4], left: Panel, right: Panel, top: Panel, bottom: Panel, back: mm(6) })
cabinet.inside.split({ along: "down", count: 3, divider: Panel("rail") }).map((cell) => cell.fit(furniture.drawer({ wall: mm(12) })))
scene.require(cabinet, { name: "fits the niche", size: { width: [0.6, 1.2] } })

scene.revise({ path: "case", relation: "frame", change: { size: [1, 0.7, 0.4] } })
console.log(scene.checkDesign().ok)
```

## revise: edit relations and sizes
<!-- revise; change a size afterwards -->

```
scene.design("case").parts[0].editable     what can be changed, by relation
scene.revise({ path, relation, change })   several edits as a list: all or none
scene.dependents("case")                   what would follow
scene.edit([{ path, change }])             the same from the Design relations panel
```

An edit that breaks a rule or closes a loop is refused and nothing changes. Open doors, looks, physics and swapped parts stay. The number of parts is fixed: change a count in the script. Pieces placed by plain numbers do not follow.

## goals: which entry to use

- Part(…) and .update({ width }) set the parameters of an imported part; goals: { drawerWidth: 0.7 } finds them for you. Use these first: the part decides how its pieces change.
- scene.revise changes one relation of any placed piece, inside a part as well. It is kept as a change of that part and repeated after .update and .replace, on top of the parameters.
- Pieces standing on a part, or fitted to it, follow both.

## check: measured against the rules
<!-- check the structure; rules; must be level; enough clearance -->

scene.checkDesign()            { ok, checked, unchecked, issues: [{ path, what, expected, actual, message }] }
scene.require(piece, { name, clearance: { to, min, max }, contact, size, level: true, flush: [a, b], inside, test })

Rules nothing can measure count as unchecked, never as passed.

## snapshot: save and bring back
<!-- snapshot; restore; undo; save the design -->

```
const saved = scene.snapshot()       plain JSON
scene.restore(saved)                 { roots, parts, notes } as new pieces
scene.sync(saved)                    sets the current design back to the saved values
scene.graph({ only: "relation" })    nodes and edges
```

notes lists what a snapshot cannot hold: motion, physics runs, bones, fur, liquids, scattered copies, worlds, sky, cameras. Those stay in the script. Restored parts keep their relations, but not .update and .replace.

## libraries: quick basics
<!-- furniture; machine; ready furniture; bolts and nuts; casing -->

furniture (table cabinet drawer door shelves stool pull knob), building (wall window door railing truss), machine (bolt nut washer fasten bearing shaft standoff flange), casing. They return plain pieces or recipes for region.fit, sized on the spot. For finished, swappable parts with goals and versions use packages: livwerk search.
