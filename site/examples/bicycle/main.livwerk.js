import { asind, atan2d, both, box, cosd, cyl, group, hide, loft, look, mod, params, plate, rod, sind, torus, tube } from "livwerk"

const { frameColor, spokeCount, teeth } = params({
  frameColor: { value: "#1f6f78", note: "Frame enamel" },
  spokeCount: { value: 32, min: 16, max: 40, step: 4, note: "Spokes per wheel" },
  teeth: { value: 44, min: 40, max: 54, step: 1, note: "Chainring teeth" },
})

const paint = look({ name: "paint", color: frameColor, metal: 0.2, rough: 0.35, coat: 1 }), chrome = { color: "#cfd3d6", metal: 1, rough: 0.18 }, black = { color: "#1b1c1e", rough: 0.6 }, rubber = { color: "#17181a", rough: 0.9 }, leather = hide({ color: "#7a4a2b" }).cut()
const R = 0.335, rear = [-0.43, R, 0], front = [0.58, R, 0], bb = [0, 0.275, 0], pitch = 0.0127
const seatTop = [-0.165, 0.8, 0], headTop = [0.395, 0.865, 0], headLow = [0.437, 0.735, 0]
const t = (n, pts, r) => tube(n, { path: pts, radius: r }).look(paint)
const wheel = (n, c) => {
  const spokes = Array.from({ length: spokeCount }, (_, i) => {
    const side = i % 2 ? 1 : -1, a = i * 360 / spokeCount, b = a + (i % 4 < 2 ? 1 : -1) * 38
    return tube("spoke", { path: [[0.021 * cosd(b), 0.021 * sind(b), side * 0.03], [0.309 * cosd(a), 0.309 * sind(a), side * 0.002]], radius: 0.001 })
  })
  return group(n, [
    torus("tire", { radius: 0.32, tube: 0.0155 }).lay("front").look(rubber), torus("rim", { radius: 0.307, tube: 0.0075 }).lay("front").look(chrome),
    cyl("hub", { radius: 0.014, height: 0.07 }).lay("front").look(chrome), ...[-0.03, 0.03].map((z) => cyl("flange", { radius: 0.024, height: 0.004 }).lay("front").center([0, 0, z]).look(chrome)),
    cyl("axle", { radius: 0.005, height: 0.125 }).lay("front").look(chrome), group("spokes", spokes, { mat: chrome }),
  ]).pin(c, { by: [0, 0, 0] })
}
const rearWheel = wheel("rearWheel", rear), frontWheel = wheel("frontWheel", front)
const frame = group("frame", [
  t("seatTube", [bb, seatTop], 0.0145), t("topTube", [[-0.155, 0.768, 0], [0.405, 0.835, 0]], 0.0135), t("downTube", [bb, [0.432, 0.752, 0]], 0.0155), t("headTube", [headLow, headTop], 0.0185),
  cyl("bottomBracket", { radius: 0.021, height: 0.07 }).lay("front").center(bb).look(paint),
  both((side, s) => t("chainstay", [[-0.01, 0.275, s * 0.02], [-0.07, 0.283, s * 0.026], [-0.16, 0.297, s * 0.046], [rear[0], rear[1], s * 0.052]], 0.008)),
  both((side, s) => t("seatstay", [[-0.16, 0.775, s * 0.012], [-0.24, 0.64, s * 0.035], [rear[0], rear[1], s * 0.055]], 0.007)),
])
const fork = group("fork", [t("crown", [[0.442, 0.72, -0.045], [0.442, 0.72, 0.045]], 0.012), both((side, s) => t("blade", [[0.442, 0.72, s * 0.042], [0.5, 0.53, s * 0.048], [front[0], front[1], s * 0.052]], 0.0095))])
const post = tube("seatPost", { path: [[-0.158, 0.78, 0], [-0.2, 0.92, 0]], radius: 0.0125 }).look(chrome)
const saddle = loft("saddle", { sections: [{ at: [-0.33, 0.935, 0], section: 0.02 }, { at: [-0.29, 0.94, 0], section: [[-0.07, -0.015], [0.07, -0.015], [0.075, 0.01], [0, 0.022], [-0.075, 0.01]] }, { at: [-0.18, 0.94, 0], section: [[-0.035, -0.022], [0.035, -0.022], [0.038, 0.008], [0, 0.018], [-0.038, 0.008]] }, { at: [-0.06, 0.935, 0], section: 0.014 }], curve: true }).look(leather)
const stem = tube("stem", { path: [headTop, [0.385, 0.905, 0], [0.452, 0.93, 0]], radius: 0.013 }).look(chrome)
const bar = tube("handlebars", { path: [[0.36, 0.95, -0.3], [0.42, 0.945, -0.18], [0.455, 0.93, -0.04], [0.455, 0.93, 0.04], [0.42, 0.945, 0.18], [0.36, 0.95, 0.3]], radius: 0.0115 }).look(chrome)
const grips = both((side, s) => tube("grips", { path: [[0.36, 0.95, s * 0.302], [0.402, 0.947, s * 0.205]], radius: 0.0165 }).look(leather))
const levers = both((side, s) => tube("levers", { path: [[0.425, 0.93, s * 0.165], [0.455, 0.915, s * 0.2], [0.43, 0.905, s * 0.28]], radius: [0.007, 0.004] }).look(chrome))
const gear = (n, teeth, holes = []) => {
  const r = teeth * pitch / (2 * Math.PI), pts = []
  for (let i = 0; i < teeth; i++) for (const [k, d] of [[0, -0.004], [0.3, -0.003], [0.42, 0.003], [0.58, 0.003], [0.7, -0.003]]) { const a = (i + k) * 360 / teeth; pts.push([(r + d) * cosd(a), (r + d) * sind(a)]) }
  return plate(n, { outline: pts, depth: 0.0022, holes, round: 0 }).look(chrome)
}
const spindle = cyl("spindle", { radius: 0.008, height: 0.125 }).lay("front").center(bb).look(chrome)
const Z = 0.042, r1 = teeth * pitch / (2 * Math.PI), r2 = 17 * pitch / (2 * Math.PI)
const cut = Array.from({ length: 5 }, (_, i) => Array.from({ length: 16 }, (_, k) => { const a = i * 72, c = [0.052 * cosd(a), 0.052 * sind(a)]; return [c[0] + 0.019 * cosd(k * 22.5), c[1] + 0.019 * sind(k * 22.5)] }))
const chainring = gear("chainring", teeth, cut).center([0, 0.275, Z]), cog = gear("cog", 17).center([rear[0], rear[1], Z])
const cranks = both((side, s) => tube("cranks", { path: [[0, 0.275, s * 0.052], [s * 0.168 * cosd(-20), 0.275 + s * 0.168 * sind(-20), s * 0.062]], radius: 0.0095 }).look(chrome))
const pedalAxles = both((side, s) => rod("pedalAxle", { radius: 0.005, height: 0.09 }).lay("front").center([s * 0.168 * cosd(-20), 0.275 + s * 0.168 * sind(-20), s * 0.1]).look(chrome))
const pedals = both((side, s) => box("pedals", { size: [0.09, 0.02, 0.085] }).center([s * 0.168 * cosd(-20), 0.275 + s * 0.168 * sind(-20), s * 0.115]).look(black))
const chain = (() => {
  const d = [bb[0] - rear[0], bb[1] - rear[1]], L = Math.hypot(...d), base = atan2d(d[1], d[0]), off = asind((r1 - r2) / L)
  const up = base + 90 + off, dn = base - 90 - off, P = (c, r, a) => [c[0] + r * cosd(a), c[1] + r * sind(a)], path = []
  const add = (p) => path.push(p)
  for (let k = 0; k <= 60; k++) add(P(bb, r1, dn + (up - dn) * k / 60))
  for (let k = 0; k <= 40; k++) add(P(rear, r2, up + (360 - (up - dn)) * k / 40))
  const long = path.reduce((s, p, i) => { const q = path[(i + 1) % path.length]; return s + Math.hypot(q[0] - p[0], q[1] - p[1]) }, 0), n = Math.round(long / pitch / 2) * 2, step = long / n
  const at = (s) => { s = mod(s, long); for (let i = 0; ; i++) { const p = path[i], q = path[(i + 1) % path.length], l = Math.hypot(q[0] - p[0], q[1] - p[1]); if (s <= l) return [p[0] + (q[0] - p[0]) * s / (l || 1), p[1] + (q[1] - p[1]) * s / (l || 1)]; s -= l } }
  const links = []
  for (let i = 0; i < n; i++) {
    const p = at(i * step), q = at((i + 1) * step), a = atan2d(q[1] - p[1], q[0] - p[0]), m = [(p[0] + q[0]) / 2, (p[1] + q[1]) / 2], w = i % 2 ? 0.0028 : 0.0042
    for (const s of [1, -1]) links.push(plate("link", { outline: [[-0.0063, -0.0035], [0.0063, -0.0035], [0.0095, 0], [0.0063, 0.0035], [-0.0063, 0.0035], [-0.0095, 0]], depth: 0.001, round: 0 }).center([m[0], m[1], Z + s * w], { lean: { right: a } }))
    links.push(cyl("pin", { radius: 0.0022, height: 0.0095, segs: 10 }).lay("front").center([p[0], p[1], Z]))
  }
  return group("chain", links, { mat: { color: "#8d8f92", metal: 1, rough: 0.35 } })
})()
const caliper = (n, c) => group(n, [both((side, s) => tube("arms", { path: [[c[0], c[1] + 0.035, s * 0.006], [c[0] + 0.005, c[1] + 0.02, s * 0.03], [c[0], c[1] - 0.012, s * 0.02]], radius: 0.005 }).look(chrome)), both((side, s) => box("pads", { size: [0.04, 0.01, 0.009] }).center([c[0], c[1] - 0.014, s * 0.0202]).look(black))])
const frontBrake = caliper("frontBrake", [0.474, 0.645]), rearBrake = caliper("rearBrake", [-0.262, 0.63])
const frontCable = tube("frontCable", { path: [[0.45, 0.915, -0.19], [0.53, 0.93, -0.1], [0.52, 0.8, -0.03], [0.476, 0.69, -0.004]], radius: 0.0022 }).look(black)
const rearCable = tube("rearCable", { path: [[0.45, 0.915, 0.19], [0.53, 0.96, 0.1], [0.46, 0.9, 0.03], [0.36, 0.853, 0.016], [-0.1, 0.798, 0.016], [-0.22, 0.74, 0.012], [-0.262, 0.672, 0.004]], radius: 0.0022 }).look(black)
group("bicycle", [rearWheel, frontWheel, frame, fork, post, saddle, stem, bar, grips, levers, spindle, chainring, cog, cranks, pedalAxles, pedals, chain, frontBrake, rearBrake, frontCable, rearCable])
