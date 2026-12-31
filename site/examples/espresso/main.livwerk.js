import { ball, both, box, corners, cyl, group, lathe, look, params, rod, slab, tube } from "livwerk"
import cup from "./cup.livwerk.js"

const { width, depth, cups, handle, body } = params({
  width: { value: 0.3, min: 0.29, max: 0.4, unit: "m", note: "Width of the machine" },
  depth: { value: 0.36, min: 0.34, max: 0.44, unit: "m", note: "Depth of the machine" },
  cups: { value: 3, min: 0, max: 3, step: 1, note: "Cups warming on top" },
  handle: { value: "#b98452", note: "Wood color" },
  body: { value: "#26343c", note: "Body color" },
})
const steel = look({ color: body, metal: 1, rough: 0.32 })
const chrome = look({ color: "#dfe2e4", metal: 1, rough: 0.1 })
const black = look({ color: "#1d1e20", rough: 0.45 })
const walnut = look({ color: handle, rough: 0.35, coat: 0.4, on: { noise: [3, 60], color: "#8a5a30", mix: 0.5 } })
const white = look({ color: "#f4f2ec", rough: 0.25, coat: 0.6 })

const base = box("base", { size: [width, 0.07, depth], round: 0.008, mat: steel })
const boiler = box("boiler", { size: [width, 0.3, 0.17], round: 0.008, mat: steel }).at([0, 0.07, 0.085 - depth / 2])
const hood = box("hood", { size: [width, 0.1, depth - 0.02], round: 0.012, mat: steel }).at([0, 0.37, -0.01])

const trayWide = width - 0.05, trayMid = depth / 2 - 0.105
base.subtract(box("tray", { size: [trayWide, 0.05, 0.17] }).center([0, 0.065, trayMid]), { chamfer: 0.002, skin: black })
const slots = Array.from({ length: 11 }, (_, i) => {
  const x = ((i - 5) * (trayWide - 0.04)) / 10
  return [[x - 0.0065, -0.07], [x + 0.0065, -0.07], [x + 0.0065, 0.07], [x - 0.0065, 0.07]]
})
const grille = slab("grille", { outline: [[-trayWide / 2, -0.085], [trayWide / 2, -0.085], [trayWide / 2, 0.085], [-trayWide / 2, 0.085]], depth: 0.005, round: 0.0008, holes: slots, mat: chrome }).center([0, 0.0695, trayMid])

const brew = cyl("group head", { radius: 0.042, height: 0.05, round: 0.004, mat: chrome }).under(hood.bottom.slide({ front: 0.09 }))
const basket = lathe("basket", { profile: [
  { radius: 0, height: 0 }, { radius: 0.016, height: 0 }, { radius: 0.033, height: 0.012, round: 0.004 },
  { radius: 0.035, height: 0.034 }, { radius: 0, height: 0.034 },
], mat: chrome }).under(brew)
lathe("handle", { profile: [
  { radius: 0, height: 0 }, { radius: 0.009, height: 0 }, { radius: 0.012, height: 0.03 },
  { radius: 0.0155, height: 0.09 }, { radius: 0.012, height: 0.125 }, { radius: 0, height: 0.13 },
], curve: true, mat: walnut }).on(basket.front.turn({ down: 4 }), { sink: 0.006 })
both((side) => tube("nozzle", { path: [
  basket.bottom, basket.bottom.slide({ [side]: 0.008, down: 0.012 }), basket.bottom.slide({ [side]: 0.018, down: 0.02 }),
], radius: 0.0045, mat: chrome }))

const wandX = 0.03 - width / 2
const joint = ball("joint", { radius: 0.013 }).look(chrome).under(hood.bottom.slide({ right: -wandX, front: 0.1 }), { sink: 0.004 })
tube("steam wand", { path: [joint, [wandX - 0.01, 0.31, 0.12], [wandX - 0.015, 0.22, 0.135], [wandX - 0.02, 0.15, 0.15]], radius: 0.0042, mat: chrome })

const panel = (left) => hood.front.slide({ left })
group("gauge", [
  cyl("rim", { radius: 0.027, height: 0.014, mat: chrome }),
  cyl("dial", { radius: 0.0235, height: 0.003, mat: white }).center([0, 0.014, 0]),
  box("needle", { size: [0.0016, 0.001, 0.02] }).look({ color: "#a3201c", rough: 0.3 }).center([0.003, 0.0162, -0.006], { spin: 35 }),
]).on(panel(width / 2 - 0.06))
for (const left of [0.04, 0.095]) cyl("knob", { radius: 0.019, height: 0.026, mat: walnut }).on(panel(left - width / 2))
for (const i of [0, 1, 2]) {
  cyl("button", { radius: 0.0085, height: 0.006 })
    .look(i ? chrome : { color: "#fff1c9", glow: { color: "#ffd88a", power: 3 } }).on(panel(0.035 - i * 0.026))
}

const posts = corners("88%", (at) => rod("rail post", { radius: 0.0035, height: 0.03, mat: chrome }).on(hood, at))
tube("cup rail", { path: [...posts.map((post) => post.tip), posts[0].tip], radius: 0.0035, curve: false, mat: chrome })
const places = [{ left: 0.07, front: 0.03, spin: -35 }, { left: -0.01, back: 0.04, spin: 130 }, { left: -0.09, front: 0.05, spin: 60 }]
places.slice(0, cups).forEach((at) => cup(white).on(hood, at))
const served = cup(white).on(grille, { spin: 40 })
cyl("coffee", { radius: 0.0286, height: 0.003 }).look({ color: "#4a2411", rough: 0.2, coat: 0.6 }).inside(served.inner("wall"), { up: 0.009 })
both((side) => cyl("foot", { radius: 0.016, height: 0.012, mat: black }).under(base, { [side]: width / 2 - 0.03, front: 0.14 }))
both((side) => cyl("foot", { radius: 0.016, height: 0.012, mat: black }).under(base, { [side]: width / 2 - 0.03, back: 0.14 }))
