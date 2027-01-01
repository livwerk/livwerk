# Placement: fit, divide, measure

## Which point moves where

| Call | Result |
| --- | --- |
| `a.on(b)` | Rests on top. On a side (`b.front`) it grows outward from there |
| `a.under(b)` | Top of `a` pressed against the underside |
| `a.against(b.front)` | Back of `a` flat on an upright face. With `{ u, v }`, `u` runs right and `v` up as you look at that face |
| `a.beside(b, "left")` | Next to it, bottoms level |
| `a.inside(b)` | Centers coincide; add `{ up: 0.02 }` to move |
| `a.pin(spot, { by: "top" })` | One point of `a` onto a point of another |
| `a.shift({ up: 0.01 })` | Nudge afterwards |

Curved things sink in slightly so they touch; write `{ sink: 0 }` for an exact meeting. `left` and `right` are the viewer's. For a character's own hands use `ownLeft` and `ownRight`.

Move a spot before using it: `.turn({ left: 22, up: 12 })` in degrees on round things, `.slide({ up: "40%" })` on flat ones. `.tip`, `.root` and `.along()` are exact points that ignore offsets. To bridge two pieces, draw a `tube` with the path `[a.tip, b.tip]` instead of placing a bar on one of them.

```js
import { ball, both, cone, look } from "livwerk"

const skin = look({ color: "#f0c9a0", rough: 0.7 })
const head = ball("head", { radius: 0.2, mat: skin })
both((side) => ball("eye", { radius: 0.022, mat: { color: "#26201c", rough: 0.3 } }).on(head.front.turn({ [side]: 22, up: 12 }), { sink: 0.012 }))
both((side) => ball("ear", { radius: [0.02, 0.045, 0.03], mat: skin }).on(head[side], { sink: 0.02 }))
cone("nose", { radius: 0.022, height: 0.05, mat: { color: "#e0894f" } }).on(head.front, { sink: 0.005 })
```

## Fill the space between two things

Do not subtract thicknesses by hand. `scene.between(a.right, b.left)` returns the room between two facing sides; split it and build pieces from its size.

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

`split` takes `count`, or `tracks` of meters, `"30%"` and `"1fr"`. Cells run in the direction of `along`; `.gaps` are the strips between them. `inset` shrinks a room by one number or per side, `face(side, thickness)` keeps one layer, `fit` centers a piece without stretching it. A room has `width`, `height`, `depth`, `size` and `center`.

For a row of ready-made pieces: `distribute([a, b, c], { between: [left.right, right.left] })`.

## Measure

Every piece has `width`, `height`, `depth` and `bounds()` with `{ min, max, size, center }`. Results in world meters come from `distanceTo(other)`, `closestPoint(p)`, `raycast({ origin, direction })`, `surface({ height, azimuth })` and `sampleSurface({ count })`. A hit works wherever a position does; `raycast` and `surface` return `null` on a miss.

Measuring fixes a piece in place, so finish moving it first.

From the shell: `livwerk ask model.livwerk.js distance cup table`, or `bounds cup`, or `list`. Same names become `leg#1`, `leg#2`; group members are `table.leg#1`.

More: repetition, joints.
