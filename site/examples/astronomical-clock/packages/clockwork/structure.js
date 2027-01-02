import { around, ball, box, corners, cosd, cyl, group, mm, plate, rand, rod, sind, torus, tube, union } from "livwerk"

export const ARCH = [[99, 34], [96, 120], [85, 235], [68, 335], [40, 420], [0, 472]].map(([x, y]) => [mm(x), mm(y)])
const mirrored = (side) => ARCH.map(([x, y]) => [x * side, y])
const up = (a) => [-sind(a), cosd(a), 0]

export function hand(name, reach, wide, mat, shape, bore) {
  const tail = reach * 0.24, h = mm(1.1)
  const blade = shape === "minute"
    ? [[-wide * 0.5, 0], [-wide * 0.42, reach * 0.62], [-wide * 1.25, reach * 0.7], [-wide * 0.2, reach * 0.8], [0, reach], [wide * 0.2, reach * 0.8], [wide * 1.25, reach * 0.7], [wide * 0.42, reach * 0.62], [wide * 0.5, 0], [wide * 0.9, -tail], [-wide * 0.9, -tail]]
    : [[-wide * 0.5, 0], [-wide * 0.42, reach * 0.5], [-wide * 1.5, reach * 0.66], [-wide * 0.3, reach * 0.76], [0, reach], [wide * 0.3, reach * 0.76], [wide * 1.5, reach * 0.66], [wide * 0.42, reach * 0.5], [wide * 0.5, 0], [wide * 0.8, -tail], [-wide * 0.8, -tail]]
  const disc = cyl("boss", { radius: wide * 2.1, height: h * 1.5, round: mm(0.3) }).lay("front").center([0, 0, h * 0.2])
  const shaped = union("blade", plate("needle", { outline: blade, depth: h, round: mm(0.2) }).pin([0, 0, 0], { by: "origin" }), disc)
    .subtract(cyl("hole", { radius: bore, height: h * 8 }).lay("front").center([0, 0, 0]))
  return group(name, [shaped], { mat })
}

export const aim = (piece, a, z) => piece.frame({ at: [0, 0, z], up: up(a), front: [0, 0, 1] })

const strap = (name, points, wide, z, thick = 4) => tube(name, {
  path: points.map(([x, y]) => [x, y, mm(z)]), up: [0, 0, 1], curve: points.length > 2,
  section: [[-wide / 2, -mm(thick / 2)], [wide / 2, -mm(thick / 2)], [wide / 2, mm(thick / 2)], [-wide / 2, mm(thick / 2)]],
})
const through = ([x, y], [u, v], to) => [to, y + ((v - y) * (to - x)) / (u - x)]
const round = (name, r, z, h, [x, y], mat) => cyl(name, { radius: mm(r), height: mm(h), round: mm(Math.min(r, h) * 0.18), mat }).lay("front").center([x, y, mm(z)])

export function skeleton({ center, escape, pivot, third, great, idler, reverse, night, brass, polish, steel, ruby }) {
  const arch = (name, z) => [1, -1].map((side) => strap(name, mirrored(side), mm(11), z))
  const plates = [
    ...arch("leg", 2), strap("spine", [[0, mm(470)], [0, mm(334)]], mm(11), 2), strap("bar", [[mm(66), center[1]], [-mm(66), center[1]]], mm(11), 2),
    strap("brace", [through(idler, great, mm(90)), idler], mm(11), 2), strap("cock", [[0, third[1]], third], mm(8), 2),
    ...[center, great, idler].map((at) => round("boss", 11, 2, 4, at)), ...[escape, pivot, third].map((at) => round("boss", 7.5, 2, 4, at)),
  ]
  const front = union("front plate", ...plates, { mat: brass })
  const edge = ARCH.map(([x, y]) => [x - mm(2), y]), low = [[mm(60), mm(140)], [mm(30), mm(152)], [0, mm(156)], [-mm(30), mm(152)], [-mm(60), mm(140)]]
  const outline = [...edge.slice(1).map(([x, y]) => [x, y - mm(3)]), ...edge.slice(1, -1).reverse().map(([x, y]) => [-x, y - mm(3)]), ...low.reverse()]
  const sky = plate("night sky", { outline, depth: mm(3), round: mm(0.4), mat: night })
  const [cx, cy] = [0, 1].map((k) => (Math.max(...outline.map((p) => p[k])) + Math.min(...outline.map((p) => p[k]))) / 2)
  sky.center([cx, cy, mm(-35.5)])
  const wide = (y) => { const i = ARCH.findIndex(([, v]) => v > y), [a, b] = [ARCH[i - 1], ARCH[i]]; return a[0] + ((b[0] - a[0]) * (y - a[1])) / (b[1] - a[1]) - mm(12) }
  const stars = Array.from({ length: 130 }, (_, i) => {
    const y = mm(165 + 285 * rand(i * 3 + 1)), x = wide(y) * (rand(i * 3 + 2) * 2 - 1), r = mm(1 + 2.6 * rand(i * 3 + 3) ** 3), n = r > mm(1.8) ? 4 : 3
    const points = Array.from({ length: n * 2 }, (_, k) => [(k % 2 ? r * 0.34 : r) * sind((k * 180) / n), (k % 2 ? r * 0.34 : r) * cosd((k * 180) / n)])
    return plate("star", { outline: points, depth: mm(0.5), round: 0, mat: polish, key: i }).center([x, y, mm(-33.9)])
  })
  const back = arch("back leg", -36).map((leg) => leg.look(brass))
  const posts = [[1, 1], [2, 1], [4, 1], [1, -1], [2, -1], [4, -1]].map(([i, side]) => {
    const spot = [ARCH[i][0] * side, ARCH[i][1]]
    return [round("pillar", 4, -17, 35, spot, brass), round("screw", 3.6, 4.7, 1.8, spot, steel)]
  })
  const jewels = [escape, pivot, third].map(([x, y]) => [
    torus("chaton", { radius: mm(4), tube: mm(0.8), mat: polish }).lay("front").center([x, y, mm(4.2)]), round("jewel", 3.5, 4.3, 1.2, [x, y], ruby),
  ])
  const ends = [[71.3, -5], [-71.3, -5], [0, 71.6]].map(([x, y]) => [mm(x), center[1] + mm(y)]), toward = ([x, y]) => { const k = mm(59) / Math.hypot(x, y - center[1]); return [x * k, center[1] + (y - center[1]) * k] }
  const studs = ends.flatMap((end, i) => [
    round("dial pillar", 2, 11.7, 15.6, end, brass), strap("dial ear", [end, toward(end)], mm(6), 20.2, 1.6).look(brass),
    round("dial screw", 2.8, 21.6, 1.4, end, steel), round("dial eye", 3.6, 20.2, 1.6, end, brass),
  ])
  const cock = [strap("minute cock", [ends[0], reverse], mm(6), 12.4, 1.4).look(brass), round("minute boss", 4, 12.4, 1.4, reverse, brass)]
  const crown = box("crown", { size: mm([84, 7, 46]), round: mm(1.5), mat: brass }).center([0, mm(470.5), mm(-17)])
  const ray = (i) => mm(i % 4 === 0 ? 20 : i % 2 ? 9.5 : 15), sun = [
    plate("sun rays", { outline: Array.from({ length: 32 }, (_, i) => [ray(i) * sind((i * 360) / 32), ray(i) * cosd((i * 360) / 32)]), depth: mm(1.6), round: mm(0.3), mat: polish }).center([0, mm(446), mm(4.8)]),
    ball("sun face", { radius: mm([8, 8, 3]), mat: polish }).center([0, mm(446), mm(5.6)], { through: true }), torus("sun rim", { radius: mm(8), tube: mm(0.7), mat: steel }).lay("front").center([0, mm(446), mm(5.8)], { through: true }),
  ]
  const feet = [1, -1].flatMap((side) => [2, -36].map((z) => box("shoe", { key: (side > 0 ? "left" : "right") + (z > 0 ? " front" : " back"), size: mm([20, 7, 12]), round: mm(1), mat: brass }).center([side * ARCH[0][0], mm(37), mm(z)])))
  return [front, sky, ...stars, ...back, ...posts.flat(), ...jewels.flat(), ...studs, ...cock, crown, ...sun, ...feet]
}

export function plinth({ oak, brass }) {
  const low = box("plinth", { size: mm([262, 20, 136]), round: mm(5), mat: oak }).at([0, mm(5), mm(-17)])
  const line = box("inlay", { size: mm([252, 2.4, 126]), round: mm(1), mat: brass }).at([0, mm(24.4), mm(-17)])
  const high = box("step", { size: mm([248, 8, 122]), round: mm(3), mat: oak }).at([0, mm(26), mm(-17)])
  const feet = corners(mm([262, 136]).map((w) => w / 2 - mm(22)), (at, i) => cyl("foot", { key: i + 1, radius: mm(12), top: mm(10), height: mm(6), round: mm(1.5), mat: brass }).under(low, { ...at, sink: mm(1) }))
  return group("stand", [low, line, high, feet])
}
