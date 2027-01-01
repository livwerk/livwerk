import { cyl, ground, group, mm, params, ring, rod, tube, wood } from "livwerk"

const { height, seat, count, splay, timber } = params({
  height: { value: 0.46, min: 0.3, max: 0.78, unit: "m", note: "Seat height" },
  seat: { value: 0.17, min: 0.13, max: 0.24, unit: "m", note: "Seat radius" },
  count: { value: 3, min: 3, max: 6, step: 1, note: "Number of legs" },
  splay: { value: 9, min: 0, max: 16, unit: "deg", note: "How far the legs lean out" },
  timber: { value: "#c08a55", note: "Wood color" },
})

const top = cyl("seat", { radius: seat, height: mm(34), round: mm(12) })
  .pin([0, height, 0], { by: "top" })

const mounts = ring(top.bottom, { count, radius: "66%" })
const legs = mounts.map(at => rod("leg", { radius: mm(13), top: mm(18) })
  .support(at, { to: ground, splay, sink: mm(4) }))
const rungs = legs.loop({ along: 0.36 }, (a, b) =>
  tube("rung", { path: [a, b], radius: mm(8.5) }))

group("stool", [top, legs, rungs], { mat: wood({ color: timber }) })
