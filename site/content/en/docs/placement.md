---
title: Placement and relationships
description: Say what sits on what. Livwerk finds the coordinates.
section: core
order: 2
---

Placement methods measure the real surfaces and move the piece into contact. They return the piece, so you can chain them.

```js livwerk
import { ball, box, corners, cyl, look } from "livwerk"

const wood = look({ color: "#b07c4c", rough: 0.55 })
const desk = box("desk", { size: [1.2, 0.04, 0.6], mat: wood }).at([0, 0.7, 0])
corners("90%", (at) => box("leg", { size: [0.05, 0.7, 0.05], mat: wood }).under(desk, at))

const lamp = cyl("lamp", { radius: 0.07, height: 0.26 }).look({ color: "#ffe3b0", glow: "#ffcf87" }).on(desk, { left: "75%", back: "40%" })
const books = box("books", { size: [0.14, 0.18, 0.22] }).look({ color: "#355c7d" }).beside(lamp, "right", { gap: 0.05 })
ball("globe", { radius: 0.06 }).look({ color: "#c8553d", rough: 0.4 }).on(books)
cyl("mug", { radius: 0.035, height: 0.09 }).look({ color: "#f1ede4", rough: 0.3 }).on(desk, { right: 0.3, front: 0.12 })
```

![A desk with a lamp, a stack of books carrying a small globe, and a mug](/docs/placement-1.webp)

## The verbs

| Method | Result |
| --- | --- |
| `.on(x)` | Sits on top. On a side spot, such as `head.front`, it grows outward from there |
| `.under(x)` | Pressed against the underside, like a table leg |
| `.hang(x, { gap })` | Hangs below; `gap` is the cord length |
| `.against(x)` | Flat against an upright face: pictures, clocks, handles |
| `.beside(x, "left")` | Next to it, bottoms level |
| `.inside(x)` | Centered inside |
| `.pin(spot, { by })` | One point of this piece onto a point of another |
| `.at([x, y, z])` | Center of the bottom at a point |
| `.center([x, y, z])` | Middle at a point |

If you never place a `ball`, `box` or `cyl`, it stands on the floor at the origin. Shapes made from points (`lathe`, `plate`, `tube` and so on) stay at the coordinates you gave.

## Options

```js
cup.on(table, { left: 0.2, front: "80%", spin: 30 })
hat.on(head, { sink: 0.02, lean: { left: 9 } })
```

Directions offset along the surface. A number is meters and a percentage is the share of the way from center to edge.

`sink` pushes in, `gap` leaves a space, `lean` tilts in degrees and `spin` turns the piece around its own axis. Soft and round things look better with a little `sink`. For furniture that should meet exactly, write `{ sink: 0 }`.

## Which way is left

`left` and `right` are what you see when you face the front of the model. That puts `left` at **+x**, `up` at +y and `front` at +z. For a character's own hands, use `ownLeft` and `ownRight`.

## Spots

A spot is a place on a piece: `.top`, `.bottom`, `.left`, `.right`, `.front`, `.back`, `.above`, `.tip`, `.root` and `.along(0…1)`. Move it before you use it:

```js livwerk
import { ball, both, cone, look, tube } from "livwerk"

const skin = look({ color: "#f0c9a0", rough: 0.7 })
const head = ball("head", { radius: 0.2 }).look(skin)
const dark = look({ color: "#26201c", rough: 0.4 })
both((side) => ball("eye", { radius: 0.022 }).look(dark).on(head.front.turn({ [side]: 22, up: 12 }), { sink: 0.012 }))
both((side) => ball("ear", { radius: [0.02, 0.045, 0.03] }).look(skin).on(head[side], { sink: 0.02 }))
cone("nose", { radius: 0.022, height: 0.05 }).look({ color: "#e0894f", rough: 0.6 }).on(head.front, { sink: 0.005 })
tube("smile", { path: [head.front.turn({ left: 18, down: 18 }), head.front.turn({ down: 26 }), head.front.turn({ right: 18, down: 18 })], radius: 0.005 }).look(dark)
```

![A round head with eyes, ears, a cone nose and a smile](/docs/placement-2.webp)

Use `.turn({ left: 22 })` on round things, in degrees. Use `.slide({ up: "40%" })` on flat ones.

A part can publish its own spots with `group(name, pieces, { spots: { handle: bar.front } })`. Others attach to them with `part.spot("handle")`.

## Measure the space between

When something has to fit between two boards, do not subtract thicknesses by hand. Take the space itself:

```js livwerk
import { ball, box, look, scene } from "livwerk"

const mat = look({ color: "#a9764a", rough: 0.55 })
const left = box("side", { size: [0.02, 0.9, 0.3], mat }).at([0.4, 0, 0])
const right = box("side", { size: [0.02, 0.9, 0.3], mat }).at([-0.4, 0, 0])

const inside = scene.between(left.right, right.left)
const rows = inside.split({ along: "up", tracks: [0.16, "1fr", "1fr", 0.05], gap: 0.02 })
for (const gap of rows.gaps) gap.fit(box("shelf", { size: gap.size, mat }))

const drawers = rows[0].split({ along: "right", count: 2, gap: 0.006 })
for (const cell of drawers) {
  const front = cell.inset({ left: 0.003, right: 0.003, top: 0.003 }).face("front", 0.02)
  const panel = front.fit(box("drawer", { size: front.size, round: 0.003 })).look({ color: "#2f5d50", rough: 0.4 })
  ball("knob", { radius: 0.013 }).look({ color: "#d3a55b", metal: 1, rough: 0.3 }).on(panel.front)
}
```

![A shelving unit with two green drawers at the bottom](/docs/placement-3.webp)

`scene.between` returns a `Room`. You can `split` it into equal cells, into tracks of fixed and flexible size, or by item width. `.gaps` gives you the strips in between, which is where the shelves go. `inset` shrinks a room, `face` takes a layer off one side, and `fit` centers a piece in it.

`fit` centers and does not stretch. Make the piece from `room.size` if it should fill the space.

For several constraints at once, see [Mechanisms](/docs/mechanisms).
