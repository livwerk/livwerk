import Wheel from "@livwerk/clockwork/wheel"
import { box, cosd, cyl, group, lathe, look, mat, mm, plate, press, rand, sind, torus, tube, words } from "livwerk"
import { disc, pile, stick } from "./pile.js"
import { aged, blued, DETAIL, nicks, polished } from "./skins.js"

export const part = {
  name: "Gear box",
  provide: "goods.gear-box",
  note: "Open dovetailed box with an old paper label and loose clock parts that lie where they come to rest",
  params: {
    width: { value: 0.26, min: 0.14, max: 0.6, unit: "m" },
    depth: { value: 0.2, min: 0.12, max: 0.5, unit: "m" },
    height: { value: 0.11, min: 0.05, max: 0.3, unit: "m" },
    wall: { value: 0.009, min: 0.005, max: 0.02, unit: "m" },
    gears: { value: 20, min: 0, max: 60, step: 1 },
    bits: { value: 44, min: 0, max: 120, step: 1, note: "Screws, rings, pinions and springs" },
    nest: { value: 0, min: 0, max: 0.2, unit: "m", note: "Radius kept free in the middle" },
    text: { value: "GEARS" },
    small: { value: "No. 7" },
    color: { value: "#8f6030", role: "wood" },
    paper: { value: "#dcc698", role: "paper" },
    detail: DETAIL,
    seed: { value: 1, min: 1, max: 999, step: 1 },
  },
}

const TAILS = 4
const board = (name, w, h, t, play) => {
  const pitch = h / TAILS, side = (s) => Array.from({ length: TAILS }, (_, i) => { const c = (i + 0.5) * pitch, [a, b] = [0.27, 0.36].map((k) => k * pitch + play); return [[w / 2 - t - play, c - a], [w / 2, c - b], [w / 2, c + b], [w / 2 - t - play, c + a]] }).flat().map(([x, y]) => [x * s, y])
  const ends = (s) => [[s * (w / 2 - t - play), -play], ...side(s), [s * (w / 2 - t - play), h + play]]
  return plate(name, { outline: [...ends(1), ...ends(-1).reverse()], depth: t + play * 2, round: play ? 0 : mm(0.5) })
}

const KINDS = (fine, half) => [
  [0.4, () => { const long = mm(13), r = mm(1.5); return { shape: stick(long, mm(2.9)), make: () => lathe("screw", { ...blued, segs: half ? 8 : 32, profile: [[0, 0], [r * 0.6, 0], ...Array.from({ length: half ? 8 : 14 }, (_, i, n = half ? 8 : 14) => [r * (i % 2 ? 1 : 0.8), mm(1) + (i * long * 0.7) / n]), [r, long * 0.76], [r * 1.95, long * 0.78], [r * 1.95, long * 0.94], [r * 1.5, long], [0, long]] }), upright: true } }],
  [0.6, (k) => { const r = mm(5 + 3.5 * Math.round(2 * k)); return { shape: disc(r, mm(2.2)), make: () => torus("ring", { radius: r - mm(1.1), tube: mm(1.1), segs: half ? 28 : 72, ...polished }) } }],
  [0.82, (k) => { const teeth = 12 + 2 * Math.round(2 * k); return { shape: disc(teeth * mm(0.42) + mm(0.6), mm(5)), make: () => Wheel({ teeth, module: mm(0.84), thick: mm(5), bore: mm(3), spokes: 0, fine, finish: blued.mat }).named("pinion"), facing: true } }],
  [1, (k) => { const r = mm(2.6), long = mm(16 + 4 * Math.round(2 * k)), turns = 11, step = half ? 45 : 30, wire = mm(0.38); return { shape: stick(long, r + mm(0.4)), make: () => tube("spring", { path: Array.from({ length: (turns * 360) / step + 1 }, (_, i) => [r * cosd(i * step), (long * i * step) / (turns * 360), r * sind(i * step)]), curve: false, up: [0, 1, 0], section: Array.from({ length: half ? 4 : 10 }, (_, i, n = half ? 4 : 10) => [wire * cosd((i * 360) / n), wire * sind((i * 360) / n)]), ...blued }), upright: true } }],
]

export default ({ width: w, depth: d, height: h, wall: t, gears, bits, nest, text, small, color, paper, detail, seed }) => {
  const half = detail < 0.7, fine = half ? 1 : 6
  const pine = mat.pine({ color, finish: "satin" }), long = (s, play = 0) => board("long side", w, h, t, play).center([0, h / 2, (s * (d - t)) / 2])
  const short = (s) => box("short side", { size: [t, h, d], round: mm(0.5), mat: pine, of: "pine" }).center([(s * (w - t)) / 2, h / 2, 0]).subtract(long(1, mm(0.03)), long(-1, mm(0.03)), box("grip", { size: [t * 3, mm(20), d * 0.36], round: mm(9.9) }).center([(s * (w - t)) / 2, h * 0.68, 0]))
  const chips = (s) => nicks(Array.from({ length: 7 }, (_, i) => { const k = (n) => rand(seed * 211 + s * 50 + i * 9 + n), x = (k(1) - 0.5) * (w - mm(8)); return i < 5 ? [[x, h, (s * d) / 2], [0.25 * (k(2) - 0.5), 1, s], mm(4 + 9 * k(3)), mm(0.5 + 0.9 * k(4))] : [[((i % 2 ? 1 : -1) * w) / 2, h * k(5), (s * d) / 2], [i % 2 ? 1 : -1, 0, s], mm(5 + 8 * k(3)), mm(0.9)] }))
  const walls = [1, -1].flatMap((s) => [long(s).look(pine).physics({ density: 500 }).subtract(...chips(s)), short(s)])
  const bottom = box("bottom", { size: [w - 2 * t, mm(5), d - 2 * t], mat: pine, of: "pine" }).at([0, mm(2), 0])

  const [lw, lh] = [w * 0.34, h * 0.44], face = d / 2 + mm(0.35), mid = h * 0.47, old = look({ name: "old label", color: paper, rough: 0.94, tile: 0.1, size: 512, on: [{ noise: [10, 15], color: "#a9824a", mix: 0.4 }, { noise: [2.4, 4], color: "#efe0b8", mix: 0.3, bump: 0.05 }, { noise: [34, 20], color: "#8f6a38", mix: 0.3 }] }), ink = { color: "#3b2415", rough: 0.9 }
  const ragged = (x, y, i) => [x + mm(0.7) * (rand(seed * 31 + i) - 0.5), y + mm(0.7) * (rand(seed * 57 + i) - 0.5)], run = (a, b, n, k) => Array.from({ length: n }, (_, i) => ragged(a[0] + ((b[0] - a[0]) * i) / n, a[1] + ((b[1] - a[1]) * i) / n, k + i))
  const corners = [[-lw / 2, -lh / 2], [lw / 2, -lh / 2], [lw / 2, lh / 2], [-lw / 2, lh / 2]], curl = (x, z) => mm(0.1) + mm(5) * Math.max(0, (x / lw + z / lh - 0.72) / 0.28) ** 2
  const sheet = press("paper", corners.flatMap((c, i) => run(c, corners[(i + 1) % 4], i % 2 ? 14 : 26, i * 40)), { thick: mm(0.25), cell: lw / (half ? 16 : 50), lift: curl, rim: mm(0.2), mat: old }).lay("front").pin([0, mid, d / 2 + mm(0.15)], { by: "origin" })
  const size = Math.min(lh * 0.36, (lw * 0.8) / (text.length * 0.82)), flat = (name, x, y, wide, tall) => box(name, { size: [wide, tall, mm(0.12)], mat: ink }).center([x, mid + y, face + mm(0.02)], { through: true })
  const frame = [1, -1].flatMap((s) => [flat("rule", 0, s * lh * 0.4, lw * 0.86, mm(0.5)), flat("rule", s * lw * 0.43, 0, mm(0.5), lh * 0.8)])
  const label = group("label", [sheet, ...frame, words("print", text, { size, depth: mm(0.14), mat: ink }).center([0, mid + lh * 0.1, face], { through: true }), flat("line", 0, -lh * 0.12, lw * 0.5, mm(0.35)), words("small print", small, { size: size * 0.5, depth: mm(0.14), mat: ink }).center([0, mid - lh * 0.25, face], { through: true }),
    ...[1, -1].map((s) => cyl("tack", { radius: mm(2.4), height: mm(1.2), round: mm(0.55), ...aged }).lay("front").center([s * lw * 0.47, mid + s * lh * 0.43, d / 2 + mm(0.8)], { through: true }))], { through: true })

  const dice = (i) => rand(seed * 101 + i * 7), wheels = Array.from({ length: gears }, (_, i) => {
    const kind = Math.floor((i * 6) / gears), teeth = [44, 36, 30, 26, 22, 18][kind], module = mm([1.25, 1.4, 1.1, 1.35, 1.2, 1.4][kind]), thick = mm(2.6 + 0.3 * (kind % 4)), finish = [polished, polished, aged][i % 3].mat
    return { ...disc((teeth / 2 + 1) * module, thick), make: () => Wheel({ teeth, module, thick, bore: mm(4 + 2 * (kind % 2)), spokes: teeth > 32 ? 5 : teeth > 24 ? 4 : 0, fine, finish }).named("gear " + (i + 1)), facing: true }
  })
  const rest = Array.from({ length: bits }, (_, i) => { const k = dice(i + 500), { shape, ...own } = KINDS(fine, half).find(([share]) => k < share)[1](dice(i + 900)); return { ...shape, ...own } })
  const loose = pile([...wheels, ...rest], { width: w - 2 * t, depth: d - 2 * t, height: h - mm(6), floor: mm(7), nest, seed }).map(({ piece: { make, thick, reach, facing, upright }, at, up, run: way }) => {
    const mid = at.map((x, k) => x + up[k] * (thick / 2) - (upright ? way[k] * reach : 0))
    return make().frame(facing ? { at: mid, up: way, front: up } : upright ? { at: mid, up: way, front: up } : { at: mid, up, front: way })
  })
  return group("gear box", [bottom, ...walls, label, ...(loose.length ? [group("loose parts", loose, { float: true, through: true })] : [])])
}
