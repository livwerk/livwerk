<!-- rope; chain; swing; string; hang from a rope; cut a rope -->
# Ropes: ropes and chains that hang, swing and can be cut

```js
import { box, chain, cyl, film, go, rope, shot } from "livwerk"

const bar = cyl("bar", { radius: 0.02, height: 1, mat: { color: "#8d6a4f", rough: 0.6 } }).lay("left").center([0, 1.2, 0], { float: true })
const seat = box("seat", { size: [0.4, 0.03, 0.16], mat: { color: "#a9764a", rough: 0.6 } }).center([0, 0.5, 0], { float: true })
rope("left rope", { from: [0.17, 1.2, 0], to: seat.top.slide({ left: 0.17 }), radius: 0.006, twist: true })
rope("right rope", { from: [-0.17, 1.2, 0], to: seat.top.slide({ right: 0.17 }), radius: 0.006, twist: true })
chain("chain", { from: [0.4, 1.2, 0], length: 0.4, link: 0.03 })
go(seat, { fall: true, push: { front: 2 } })
film({ size: [640, 360] })
shot(3, { look: [bar, seat], from: { left: 35, up: 5 } })
```

rope(name, { from, to, length | slack, radius, twist, stiff, damp, grip, cut: { at: 2, where: 0.4 } }); chain takes link and wire instead of radius and twist.
Ends: a spot on a piece (the rope follows it and holds it up if it falls) or a point in space. Without to the end hangs free. length is in meters, slack: 1.1 is 10 % longer than the distance.
A rope never gets longer. It slides over other pieces, not over another rope.

