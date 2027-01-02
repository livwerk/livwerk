import { ball, box, cosd, cyl, group, limb, look, mm, sind, torus, tube } from "livwerk"

export const part = {
  name: "Double wishbone",
  provide: "vehicle.suspension",
  note: "Two A-arms, upright, coil spring over damper and track rod for the left side; .mirror() for the right. Origin at the wheel center at rest, the car is to the right",
  params: {
    travel: { value: 0, min: -0.07, max: 0.07, unit: "m", note: "Wheel up or down; arms, spring and camber follow" },
    steer: { value: 0, min: -35, max: 35, unit: "deg" },
    reach: { value: 0.42, min: 0.3, max: 0.6, unit: "m", note: "From the wheel center to the inner pivots" },
    upper: { value: 0.25, min: 0.16, max: 0.4, unit: "m", note: "Length of the upper arm; sets the camber" },
    coils: { value: 7, min: 4, max: 11, step: 1 },
    accent: { value: "#e9540a", role: "accent", note: "Spring color" },
  },
  goals: { camber: { by: "upper", unit: "deg", note: "Tilt of the wheel, negative when its top leans to the car" } },
  physics: { density: 2700 },
}

const add = (a, b, k = 1) => a.map((x, i) => x + b[i] * k), len = (a) => Math.hypot(...a), sub = (a, b) => add(a, b, -1)
const meet = (p, r, q, s) => {
  const d = sub(q, p), l = len(d), a = (r * r - s * s + l * l) / (2 * l), h = r * r - a * a
  if (h < 0) throw new Error("The upper arm does not reach the upright. Change upper or reach")
  const k = Math.sqrt(h) / l, mid = add(p, d, a / l)
  return [mid[0] + d[1] * k, mid[1] - d[0] * k]
}
const around = (v, n, a) => { const c = cosd(a), s = sind(a), d = (v[0] * n[0] + v[1] * n[1] + v[2] * n[2]) * (1 - c); return [v[0] * c + (n[1] * v[2] - n[2] * v[1]) * s + n[0] * d, v[1] * c + (n[2] * v[0] - n[0] * v[2]) * s + n[1] * d, v[2] * c + (n[0] * v[1] - n[1] * v[0]) * s + n[2] * d] }

const LOW = [-0.07, -0.125], HIGH = [-0.095, 0.135], STEER = [-0.1, -0.03, -0.125]
const pose = ({ travel, reach, upper }) => {
  const inLow = [-reach, -0.11], inHigh = [-reach * 0.82, 0.125], lower = len(sub(LOW, inLow)), tall = len(sub(HIGH, LOW)), rest = Math.atan2(HIGH[1] - LOW[1], HIGH[0] - LOW[0])
  const at = (a) => { const low = add(inLow, [Math.cos(a), Math.sin(a)], lower), high = meet(low, tall, inHigh, upper), tilt = ((Math.atan2(high[1] - low[1], high[0] - low[0]) - rest) * 180) / Math.PI, [x, y] = [-LOW[0], -LOW[1]]; return { low, high, tilt, hub: [low[0] + x * cosd(tilt) - y * sind(tilt), low[1] + x * sind(tilt) + y * cosd(tilt)] } }
  let [a, b] = [-0.6, 0.6]
  for (let i = 0; i < 50; i++) { const m = (a + b) / 2; if (at(m).hub[1] < travel) a = m; else b = m }
  return { inLow, inHigh, ...at((a + b) / 2) }
}

export default ({ travel, steer, reach, upper, coils, accent }) => {
  const { inLow, inHigh, low, high, tilt, hub } = pose({ travel, reach, upper }), free = { float: true, through: true }
  const alloy = look({ name: "forged arm", color: "#8f9399", metal: 1, rough: 0.34 }), dark = look({ name: "cast upright", color: "#34373b", metal: 1, rough: 0.48 }), steel = look({ name: "bright steel", color: "#c4c8cc", metal: 1, rough: 0.2 }), rubber = look({ name: "bushing", color: "#111213", rough: 0.85 }), spring = look({ name: "spring", color: accent, rough: 0.35, coat: 0.7 })
  const flat = (p, z = 0) => [p[0], p[1], z]
  const arm = (name, ball2, inner, wide, r) => group(name, [
    ...[1, -1].flatMap((s) => [
      tube("leg", { path: [flat(ball2, s * mm(8)), flat(add(ball2, sub(inner, ball2), 0.35), s * wide * 0.5), flat(inner, s * wide)], radius: mm(r), curve: true, mat: alloy, ...free }),
      cyl("eye", { radius: mm(r + 8), height: mm(34), round: mm(2), mat: alloy }).lay("front").center(flat(inner, s * wide), free), cyl("bushing", { radius: mm(r + 3), height: mm(40), round: mm(2), mat: rubber }).lay("front").center(flat(inner, s * wide), free), cyl("bolt", { radius: mm(6), height: mm(56), round: mm(1), mat: steel }).lay("front").center(flat(inner, s * wide), free),
    ]),
    tube("brace", { path: [flat(add(ball2, sub(inner, ball2), 0.5), wide * 0.62), flat(add(ball2, sub(inner, ball2), 0.5), -wide * 0.62)], radius: mm(r - 3), mat: alloy, ...free }), ball("joint", { radius: mm(r + 7), mat: dark }).center(flat(ball2), free),
  ])
  const turn = (v) => around([v[0] * cosd(tilt) - v[1] * sind(tilt), v[0] * sind(tilt) + v[1] * cosd(tilt), v[2]], axis, steer), pin = sub(flat(high), flat(low)), axis = pin.map((x) => x / len(pin))
  const center = add(flat(low), turn([-LOW[0], -LOW[1], 0]))
  const upright = group("upright", [
    limb("post", { path: [flat(LOW), [mm(-52), mm(-70), 0], [mm(-46), 0, 0], [mm(-60), mm(75), 0], flat(HIGH)], radius: mm([15, 21, 27, 20, 14]), mat: dark, ...free }), limb("steering arm", { path: [[mm(-50), mm(-25), 0], [mm(-74), mm(-30), mm(-65)], STEER], radius: mm([18, 13, 10]), mat: dark, ...free }),
    cyl("bearing", { radius: mm(56), height: mm(46), round: mm(5), mat: dark }).lay("left").center([mm(-38), 0, 0], free), cyl("hub", { radius: mm(31), height: mm(118), round: mm(3), mat: steel }).lay("left").center([mm(8), 0, 0], free), torus("seal", { radius: mm(36), tube: mm(4), mat: rubber }).lay("left").center([mm(-14), 0, 0], free),
  ], { spots: { axis: [0, 0, 0] } }).frame({ at: center, up: turn([0, 1, 0]), front: turn([0, 0, 1]) })
  upright.socket("hub", { at: [0, 0, 0], facing: "left", note: "Takes a wheel" })

  const foot = add(flat(add(inLow, sub(low, inLow), 0.62)), [0, mm(14), 0]), head = [-reach * 0.9, 0.4, 0], line = sub(head, foot), long = len(line), way = line.map((x) => x / long), side = [way[1], -way[0], 0], on = (d) => add(foot, way, d), seat = [mm(86), long - mm(42)]
  const turns = coils + 1.5, n = Math.round(turns * 20), wire = Array.from({ length: n + 1 }, (_, i) => { const t = i / n, dead = 0.75 / turns, climb = t < dead ? t * 0.2 : t > 1 - dead ? 1 - (1 - t) * 0.2 : dead * 0.2 + ((t - dead) / (1 - 2 * dead)) * (1 - dead * 0.4), a = t * turns * 360; return add(add(on(seat[0] + mm(7) + climb * (seat[1] - seat[0] - mm(14))), side, mm(41) * cosd(a)), [0, 0, 1], mm(41) * sind(a)) })
  const rod = (name, a, b, r, mat) => tube(name, { path: [on(a), on(b)], radius: mm(r), mat, ...free })
  const strut = group("coilover", [
    rod("damper", mm(16), long * 0.6, 23, dark), rod("piston", long * 0.58, long - mm(14), 9, steel), rod("lower perch", seat[0] - mm(8), seat[0], 50, alloy), rod("upper perch", seat[1], seat[1] + mm(8), 50, alloy), rod("bump stop", seat[1] - mm(34), seat[1], 17, rubber), tube("spring", { path: wire, radius: mm(6.2), curve: true, mat: spring, ...free }),
    ...[foot, head].map((p) => cyl("eye", { radius: mm(17), height: mm(32), round: mm(2), mat: alloy }).lay("front").center(p, free)),
  ])
  const end = add(center, turn(STEER)), rack = [-reach * 0.9, -0.03, STEER[2]]
  const track = group("track rod", [tube("rod", { path: [end, rack], radius: mm(8), mat: steel, ...free }), ball("end", { radius: mm(15), mat: dark }).center(end, free), tube("boot", { path: [add(rack, sub(end, rack), 0.28), rack, add(rack, [mm(-40), 0, 0])], radius: mm(22), mat: rubber, ...free })])
  const rail = box("subframe", { size: [mm(30), 0.6, 0.34], round: mm(6), mat: alloy }).center([-reach - mm(34), 0.15, 0], free)
  return group("suspension", [arm("lower arm", low, inLow, 0.14, 13), arm("upper arm", high, inHigh, 0.1, 10), upright, strut, track, rail], free).measure("camber", -tilt)
}
