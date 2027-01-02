<!-- place; kit place; position; put one thing on another; move a piece; stack -->
# Placement

```
a.on(b)              bottom touches b.top; on b.front it grows outward
a.under(b)           top touches b.bottom
a.hang(b, { gap })   suspended below b
a.against(b.front)   back flat on an upright face; { u, v }: right, up on that face
a.beside(b, "left")  next to it, bottoms level
a.inside(b)          centers coincide; { up: 0.02 } moves it
a.at([x, y, z])      bottom center
a.center([x, y, z])  center
a.pin(spot, { by: "top" })  a point of a onto a point of b
a.shift({ up: 0.01 })       nudge afterwards
```

## relation: spots on round and flat faces, bridges
<!-- spots; eyes on a head; something on a round surface; tilt; lean; slanted -->

- Curved things sink in slightly so they touch; `{ sink: 0 }` meets exactly.
- `left`, `right`: the viewer's. A character's own: `ownLeft`, `ownRight`.
- Move a spot first: `.turn({ left: 22, up: 12 })` in degrees on round things, `.slide({ up: "40%" })` on flat ones.
- `lean: { right: 20 }` tips the top to the right, so the right side ends lower.
- `.tip`, `.root`, `.along(0.5)` are exact points of long pieces and ignore offsets.
- Bridge two pieces with a `tube` whose path is `[a.tip, b.tip]`.

```js
import { ball, both, cone, look } from "livwerk"

const skin = look({ color: "#f0c9a0", rough: 0.7 })
const head = ball("head", { radius: 0.2, mat: skin })
both((side) => ball("eye", { radius: 0.022, mat: { color: "#26201c", rough: 0.3 } }).on(head.front.turn({ [side]: 22, up: 12 }), { sink: 0.012 }))
both((side) => ball("ear", { radius: [0.02, 0.045, 0.03], mat: skin }).on(head[side], { sink: 0.02 }))
cone("nose", { radius: 0.022, height: 0.05, mat: { color: "#e0894f" } }).on(head.front, { sink: 0.005 })
```

## room: shelves, drawers, cells between two sides
<!-- rooms; shelves; bookcase; cabinet; divide a space; fit between two sides -->

Do not subtract thicknesses by hand: take the room between facing sides, split it, build from its size.

```js
import { ball, both, box, look, scene } from "livwerk"

const oak = look({ color: "#a9764a", rough: 0.55 })
const sides = both((side, s) => box("side", { size: [0.02, 0.9, 0.3], mat: oak }).at([s * 0.4, 0, 0]))
const room = scene.between(sides.left.right, sides.right.left)
const rows = room.split({ along: "up", tracks: [0.16, "1fr", "1fr", 0.05], gap: 0.02 })
for (const gap of rows.gaps) gap.fit(box("shelf", { size: gap.size, mat: oak }))

for (const cell of rows[0].split({ along: "right", count: 2, gap: 0.006 })) {
  const front = cell.inset({ left: 0.003, right: 0.003, top: 0.003 }).face("front", 0.02)
  const panel = front.fit(box("drawer", { size: front.size, mat: { color: "#2f5d50", rough: 0.4 } }))
  ball("knob", { radius: 0.013, mat: { color: "#d3a55b", metal: 1, rough: 0.3 } }).on(panel.front)
}
```

```
split({ along, count | tracks, gap })  tracks: meters, "30%", "1fr". Cells run along; .gaps are the strips between
inset(0.01 | { left, top, … })         shrink
face(side, thickness)                  keep one layer
fit(piece)                             center it, no stretching
width height depth size center
```

Ready-made pieces in a row: `distribute([a, b, c], { between: [left.right, right.left] })`.

## measure: sizes, distances, ray hits
<!-- measure; size of a piece; distance between pieces; where is a point -->

```
width height depth
bounds()                          { min, max, size, center }
distanceTo(other)                 { distance, from, to }
closestPoint(p)
raycast({ origin, direction })    null on a miss
surface({ height, azimuth })      null on a miss
sampleSurface({ count })
```

- World meters. A hit works wherever a position does.
- Measuring locks the piece: finish moving it first.
- Shell: `livwerk ask model.livwerk.js distance cup table`, or `bounds cup`, or `list`.
- Same names become `leg#1`, `leg#2`; group members are `table.leg#1`.
