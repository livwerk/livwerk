import Wheel from "@livwerk/clockwork/wheel"
import { ball, box, cosd, cyl, group, keys, lathe, limb, mat, mm, plate, sind, tube } from "livwerk"
import { aged, blued, enamel, polished } from "./skins.js"

export const part = {
  name: "Clock striker",
  provide: "mechanism.striker",
  note: "A cam cut from the chart of angles pushes a rack, the rack turns the post and the post swings the hammer. 0 degrees points left, positive angles come to the front",
  params: {
    high: { value: 0.23, min: 0.12, max: 0.6, unit: "m", note: "Height of the arm" },
    reach: { value: 0.178, min: 0.06, max: 0.4, unit: "m", note: "From the post to the hammer" },
    tail: { value: 0.05, min: 0.03, max: 0.2, unit: "m", note: "From the post to the counterweight" },
    drive: { value: 0.076, min: 0.056, max: 0.4, unit: "m", note: "From the post to the side of the clock that turns the shaft" },
    chart: { value: [[0, -112], [0.55, -52], [1, -108], [1.55, -24], [2.05, -98], [2.6, -7]], note: "Seconds and degrees, one turn of the cam with the way back" },
    back: { value: 0.6, min: 0.2, max: 3, unit: "s", note: "Time from the last beat to the start" },
    time: { value: 0, min: 0, max: 20, unit: "s", note: "Moment of the chart it is shown at" },
  },
}

const PINION = { teeth: 12, module: mm(0.75) }, R = (PINION.teeth * PINION.module) / 2, ROLLER = mm(2.2), LOW = mm(9.5), AXIS = mm(28), PLANE = mm(-7), CROWN = { pins: 24, radius: mm(10.5) }, LEAVES = 8
const mms = (list) => list.map((p) => mm(p)), travel = (deg) => (R * deg * Math.PI) / 180, mod = (x, n) => ((x % n) + n) % n
const beat = (rows, t) => {
  const i = rows.findIndex(([at]) => at > t)
  if (i <= 0) return rows.at(i && -1)[1]
  const [[a, p], [b, q]] = [rows[i - 1], rows[i]], u = (t - a) / (b - a)
  return p + (q - p) * u * u * (3 - 2 * u)
}
const cycle = ({ chart, back }) => { const start = chart[0][0], period = chart.at(-1)[0] - start + back; return { start, period, top: chart.at(-1)[0], at: (t) => beat([...chart, [start + period, chart[0][1]]], start + mod(t - start, period)) } }

export function swing(striker, rows, { at = 0, secs, hit } = {}) {
  const turn = cycle({ chart: part.params.chart.value, back: part.params.back.value, ...striker.changes().params }), shift = hit === undefined ? at : hit - turn.top, from = rows ? rows[0][0] : at, until = rows ? rows.at(-1)[0] : at + (secs ?? turn.period), n = Math.ceil((until - from) * 48)
  const times = Array.from({ length: n + 1 }, (_, i) => from + ((until - from) * i) / n), angle = (t) => (rows ? beat(rows, t) : turn.at(t - shift)), cam = (t) => (-360 * (t - shift - turn.start)) / turn.period
  const names = Object.keys(striker.joints()), find = (name) => names.find((n) => n === name || n.endsWith("." + name))
  keys(striker, { joint: { [find("sweep")]: times.map((t) => [t, -angle(t)]), [find("rack")]: times.map((t) => [t, travel(angle(t))]), [find("cam")]: times.map((t) => [t, cam(t)]) } }, { ease: "linear" })
  return striker
}

export default ({ high, reach, tail, drive, chart, back, time }) => {
  const turn = cycle({ chart, back }), rest = Math.min(...chart.map(([, a]) => a)), axle = travel(rest) - mm(15.2) - LOW, round = (name, r, h, z, mat, at = [axle, AXIS]) => cyl(name, { radius: r, height: h, round: Math.min(r, h) * 0.15, ...mat }).lay("front").center([...at, z], { through: true })
  const pitch = Array.from({ length: 240 }, (_, i) => { const a = i * 1.5, s = LOW + travel(turn.at(turn.start + (turn.period * a) / 360) - rest); return [s * cosd(a), s * sind(a)] })
  const edge = pitch.map(([x, y], i) => { const [a, b] = [pitch.at(i - 1), pitch[(i + 1) % 240]], [dx, dy] = [b[0] - a[0], b[1] - a[1]], l = Math.hypot(dx, dy); return [x - (dy / l) * ROLLER, y + (dx / l) * ROLLER] })
  const holes = [60, 180, 300].map((a) => Array.from({ length: 16 }, (_, i) => [mm(4.6) * cosd(a) + mm(1.3) * cosd(i * 22.5), mm(4.6) * sind(a) + mm(1.3) * sind(i * 22.5)]))

  const spin = (name, kids) => group(name, kids, { through: true, spots: { axis: kids[0].axis } }).hinge("axis")
  const shaft = spin("drive shaft", [
    cyl("shaft", { radius: mm(1.5), height: drive + axle - CROWN.radius + mm(4), ...blued }).lay("left").center([-(drive - axle + CROWN.radius) / 2 + mm(1), AXIS, mm(-25)]),
    Wheel({ teeth: LEAVES, module: (2 * CROWN.radius) / CROWN.pins, thick: mm(4.5), bore: mm(3), spokes: 0, finish: blued.mat }).named("pinion").frame({ at: [axle - CROWN.radius, AXIS, mm(-25)], up: [0, 1, 0], front: [1, 0, 0] }),
    cyl("sleeve", { radius: mm(3), height: mm(6), round: mm(0.5), ...polished }).lay("left").center([(axle - CROWN.radius - drive) / 2, AXIS, mm(-25)], { through: true }),
  ])
  const cam = spin("cam", [
    round("arbor", mm(1.6), mm(34), mm(-12), blued), plate("snail", { outline: edge, depth: mm(3), round: mm(0.3), holes, ...polished }).pin([axle, AXIS, PLANE], { by: "origin" }), round("hub", mm(3), mm(5), PLANE, polished), round("crown", mm(12.2), mm(1.6), mm(-17), polished),
    ...Array.from({ length: CROWN.pins }, (_, i) => round("crown pin", mm(0.6), mm(4), mm(-19.5), blued, [axle + CROWN.radius * cosd(i * 15), AXIS + CROWN.radius * sind(i * 15)])),
  ])
  cam.drives(shaft, CROWN.pins / LEAVES)

  const step = Math.PI * PINION.module, tooth = (k) => [[-0.42, 0], [-0.13, 1.9], [0.13, 1.9], [0.42, 0]].map(([x, y]) => [(k + 0.5 + x) * step, y * PINION.module]), low = -mm(3.2), root = -R - 1.1 * PINION.module
  const bar = plate("bar", { outline: [[mm(-13.4), low], [mm(28), low], [mm(28), 0], ...Array.from({ length: 7 }, (_, i) => tooth(4 - i).reverse()).flat(), [mm(-13.4), 0]], depth: mm(4), round: 0, ...polished }).frame({ at: [0, AXIS, root], up: [0, 0, 1], front: [0, -1, 0] })
  const rack = group("rack", [bar, ...[1, -1].map((s) => box("cheek", { size: mm([8, 4, 0.9]), round: mm(0.3), ...polished }).center([mm(-12.5), AXIS, PLANE + s * mm(2)], { through: true })), round("roller", ROLLER, mm(3), PLANE, blued, [mm(-15.2), AXIS]), round("roller pin", mm(0.8), mm(5.6), PLANE, polished, [mm(-15.2), AXIS])], { through: true }).rail("left", [travel(-130), travel(60)])

  const head = lathe("hammer", { segs: 56, ...polished, profile: mms([[0, -13], [4.5, -12.4], [7.6, -10.6], [8.6, -8], [7.4, -7], [7.4, -5.6], [9.8, -4.4], [9.8, 4.4], [7.4, 5.6], [7.4, 7], [8.6, 8], [7.6, 10.6], [4.5, 12.4], [0, 13]]) }).lay("front").center([reach, high, 0], { through: true })
  const band = cyl("band", { radius: mm(10), height: mm(5.4), round: mm(0.5), mat: enamel }).lay("front").center([reach, high, 0], { through: true })
  const sweep = spin("sweep", [
    cyl("shaft", { radius: mm(2.4), height: high - mm(6), ...blued }).center([0, (high + mm(14)) / 2, 0]),
    Wheel({ ...PINION, thick: mm(6), bore: mm(4.8), spokes: 0, finish: blued.mat }).named("pinion").frame({ at: [0, AXIS, 0], up: [0, 0, -1], front: [0, 1, 0] }),
    lathe("hub", { segs: 48, ...polished, profile: mms([[0, -11], [6.4, -11], [7, -10], [5.6, -8], [8.6, -5], [9, 0], [8.6, 5], [5.6, 8], [6.2, 10], [4, 12.5], [0, 13.5]]) }).center([0, high + mm(1.2), 0], { through: true }),
    limb("beam", { path: [[-tail, high, 0], [0, high, 0], [reach * 0.55, high, 0], [reach, high, 0]], radius: mm([3, 4.2, 3.2, 2.5]), ...polished }),
    ...[mm(13), reach - mm(15)].map((x) => cyl("collar", { radius: mm(5), height: mm(3), round: mm(1.2), ...polished }).lay("left").center([x, high, 0], { through: true })),
    ball("weight", { radius: mm(17), ...polished }).center([-tail, high, 0], { through: true }), cyl("lock nut", { radius: mm(5.5), height: mm(4), round: mm(0.6), segs: 6, ...blued }).lay("left").center([-tail + mm(19), high, 0], { through: true }),
    head, band,
  ])

  const [x0, x1, z0, z1] = mm([-58, 34, -34, 28]), mid = [(x0 + x1) / 2, (z0 + z1) / 2], slab = (name, inset, tall, y, skin) => box(name, { size: [x1 - x0 - 2 * inset, tall, z1 - z0 - 2 * inset], round: Math.min(mm(1.2), tall * 0.3), ...skin }).at([mid[0], y, mid[1]], { float: true })
  const pillar = (x, z) => lathe("pillar", { segs: 28, ...aged, profile: mms([[0, 0], [3.4, 0], [3.4, 2], [2.1, 3.6], [1.9, 9], [2.6, 17], [1.9, 27], [2.1, 32.4], [3.4, 34], [3.4, 36], [0, 36]]) }).at([x, mm(10), z])
  const posts = [[x0 + mm(7), z0 + mm(5)], [x0 + mm(7), z1 - mm(6)], [x1 - mm(6), z0 + mm(5)], [x1 - mm(6), z1 - mm(6)]]
  const deck = plate("deck", { outline: [[x0 + mm(2), -z1 + mm(2)], [x1 - mm(2), -z1 + mm(2)], [x1 - mm(2), -z0 - mm(2)], [x0 + mm(2), -z0 - mm(2)]].map((at) => ({ at, round: mm(5) })), depth: mm(2.4), round: mm(0.4), holes: [Array.from({ length: 24 }, (_, i) => [axle + mm(13) * cosd(i * 15), mm(3) + mm(15) * sind(i * 15)])], ...aged }).frame({ at: [0, mm(47.2), 0], up: [0, 0, -1], front: [0, 1, 0] })
  const column = lathe("column", { segs: 48, ...aged, profile: mms([[3, 48.4], [11, 48.4], [11, 50.4], [8, 52], [9, 54], [6.2, 58], [5.6, 66], [6.6, 92], [5.2, high * 1000 - 44], [5, high * 1000 - 34], [7, high * 1000 - 31], [7, high * 1000 - 28], [5.4, high * 1000 - 26], [7.4, high * 1000 - 16], [7.4, high * 1000 - 12.4], [3, high * 1000 - 12.4], [3, 48.4]]) }).pin([0, 0, 0], { by: "origin" })
  const stand = (name, x, z, top, wide) => [box(name, { size: [wide, top - mm(10), mm(2.4)], round: mm(0.6), ...aged }).at([x, mm(10), z], { float: true }), round(name + " boss", wide * 0.72, mm(3), z, aged, [x, top])]
  const spring = tube("hairspring", { path: Array.from({ length: 145 }, (_, i) => { const r = mm(2.8 + (9.5 * i) / 144); return [r * cosd(i * 10), mm(39), r * sind(i * 10)] }), up: [0, 1, 0], section: mms([[-0.18, -1.2], [0.18, -1.2], [0.18, 1.2], [-0.18, 1.2]]), curve: false, ...blued })
  const frame = group("stand", [
    slab("plinth", 0, mm(8), 0, { of: "walnut", mat: mat.walnut({ finish: "oiled" }) }), slab("plate", mm(4), mm(2), mm(8), aged), ...posts.map(([x, z]) => pillar(x, z)), ...posts.map(([x, z]) => cyl("nut", { radius: mm(2.8), height: mm(1.6), round: mm(0.4), ...blued }).center([x, mm(48.9), z], { through: true })),
    deck, column, ...stand("front cock", axle, mm(1), AXIS, mm(5)), ...stand("back cock", axle, mm(-28), AXIS, mm(5)),
    box("shaft cock", { size: mm([3, 21, 6]), round: mm(0.8), ...aged }).at([x0 + mm(6), mm(10), mm(-25)], { float: true, through: true }), cyl("collar", { radius: mm(5), height: mm(2.4), round: mm(0.6), ...aged }).lay("left").center([-drive + mm(1.2), AXIS, mm(-25)], { float: true, through: true }),
    box("rack bed", { size: mm([38, 1.6, 4]), round: mm(0.4), ...aged }).center([mm(3), AXIS - mm(2.9), PLANE], { float: true }), box("bridge", { size: mm([4, 15.4, 2]), ...aged }).at([mm(17), mm(10), mm(-10.6)], { float: true, through: true }), box("staple", { size: mm([4, 1.6, 7]), round: mm(0.4), ...aged }).center([mm(17), AXIS + mm(3), mm(-8)], { float: true, through: true }),
    spring, cyl("stud", { radius: mm(0.9), height: mm(9), ...blued }).center([mm(12.2), mm(42), 0], { float: true, through: true }),
  ], { through: true })
  const now = turn.at(time)
  return group("striker", [frame, shaft, cam, rack, sweep], { through: true, spots: { base: [0, 0, 0] } }).pose({ sweep: -now, rack: travel(now), cam: (-360 * (time - turn.start)) / turn.period })
}
