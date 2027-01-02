import { fabric, group, look, slab, tube } from "livwerk"
import settee, { pillow } from "./settee.livwerk.js"
import armchair from "./armchair.livwerk.js"
import { arcLamp, drumTable, longTable, lowLamp, sideTable } from "./tables.livwerk.js"
import hearth, { logRack } from "./hearth.livwerk.js"
import chandelier from "./lights.livwerk.js"
import { bookPile, bookRow, console, openShelf } from "./storage.livwerk.js"
import { bottleVase, bowl, candle, cupSet, moonJar, orb, pot, tallVase } from "./ceramics.livwerk.js"
import { livingDrapes, rug, throwBlanket } from "./textiles.livwerk.js"
import painting from "./art.livwerk.js"
import pachira from "../plants/pachira.livwerk.js"
import { branches } from "../plants/bouquet.livwerk.js"
import { rounded } from "./tables.livwerk.js"
import { slats } from "../lib/parts.livwerk.js"
import { ceiling } from "../plan.livwerk.js"
import { brass, oak, paint, walnut } from "../stock.livwerk.js"

const cloth = {
  beige: fabric({ name: "cushionBeige", color: "#b89f7c", thread: 2.6, slub: 0.5 }).cut(),
  white: fabric({ name: "cushionWhite", color: "#d8d0c1", thread: 2.2, slub: 0.4 }).cut(),
  camel: fabric({ name: "knitCamel", color: "#a2764a", thread: 4.2, slub: 0.3 }).cut().sheen(0.2),
}

const sofaAt = (name, W, D, seats, seed, at, spin, cushions) => {
  const k = W / 2.28
  return group(name, [settee("settee", W, D, seats, seed), ...cushions.map(([kind, x, z, turn, lean, size], i) => pillow("cushion" + i, cloth[kind], { seed: seed + i, w: 0.5 * size, h: 0.5 * size }).pin([x * k, 0.505 + 0.25 * size, z * k], { by: [0, 0, 0], spin: turn, lean: { back: -lean }, through: true }))]).pin(at, { by: [0, 0, 0], spin })
}

export default (room) => {
  cloth.navy = look({ name: "accentCushions", color: room.cushions, rough: 0.9, sheen: [0.06, 0.08, 0.11], on: [{ noise: 60, color: "#2a3a50", mix: 0.4 }] })
  const put = (p, at, spin = 0) => p.pin(at, { by: [0, 0, 0], spin })
  put(rug("livingRug", 4.3, 3.1), [0.45, 0.001, 2.95])
  sofaAt("mainSofa", 2.74, 1.04, room.seats, 42, [0.35, 0, 0.72], 0, [["navy", -0.86, -0.06, 12, -20, 1.05], ["beige", -0.55, 0.06, -9, -26, 1], ["navy", 0.86, -0.06, -14, -19, 1.05], ["white", 0.56, 0.05, 5, -28, 0.92]])
  sofaAt("sideSofa", 2.46, 0.94, 3, 63, [3.3, 0, 3.25], -90, [["white", -0.84, -0.03, 14, -20, 1], ["beige", 0.86, -0.02, -12, -20, 1]])
  put(armchair("armchairA"), [-2.38, 0, 2.47], 66)
  put(armchair("armchairB"), [-2.28, 0, 4.27], 106)
  put(longTable(), [0.05, 0.015, 2.75])
  put(drumTable(), [1.47, 0.015, 3.44], 20)
  put(sideTable(), [2.12, 0, 0.98], 200)
  put(arcLamp(), [2.45, 0, 0.35], -28)
  put(lowLamp(), [-2.75, 0, 3.37])
  put(chandelier(room.rings), [0.4, 0, 3.3])
  put(hearth(), [-3.75, 0, 6.55], -161.5)
  put(logRack(), [-4.62, 0, 5.3], 90)
  put(openShelf(), [0.42, 0, -0.13])
  put(console(), [-4.7, 0, 0.3], 90)
  slats("hearthSlats", walnut, { axis: "z", at: -4.91, face: 1, a: 5.12, b: 7.8, y0: 0, y1: ceiling - 0.02, back: paint.shadow })
  livingDrapes(room.drapes)
  put(throwBlanket("throw", cloth.camel), [1.27, 0.535, 0.745], -5)
  put(painting("shorelinePainting", "shoreline", 1.5, 1, { wood: walnut }), [-4.91, 1.75, 0.3], 90)
  put(painting("strataPainting", "strata", 2.45, 2.35, { wood: oak, thick: 0.03 }), [-4.892, 4.95, 3.4], 90)

  put(group("vaseWithBranches", [tallVase(), branches("oliveBranches", { count: 9, high: 0.62, spread: 0.3 }).pin([0, 0.36, 0], { by: [0, 0, 0] })]), [-4.72, 0.69, -0.28], 20)
  put(moonJar(), [-4.7, 0.69, 0.06])
  put(bowl(0.13, 0.06, paint.celadon), [-4.7, 0.69, 0.42])
  put(bookPile("consoleBooks", 4, 3), [-4.7, 0.69, 0.86], 90)
  const tray = slab("trayBase", { outline: rounded(0.4, 0.27, 0.04), depth: 0.012, round: 0.003 }).at([0, 0, 0])
  tray.material = walnut.cut({ grain: "w" }).polish(0.4)
  const [cupA, cupB] = cupSet()
  put(group("tray", [tray, tube("trayRim", { path: rounded(0.39, 0.26, 0.038).map(([x, z]) => [x, 0.0135, z]), section: 0.0032, loop: true, mat: brass }), cupA.pin([-0.1, 0.012, 0.04], { by: [0, 0, 0], spin: 20 }), cupB.pin([0.02, 0.012, -0.05], { by: [0, 0, 0], spin: 160 }), candle().pin([0.13, 0.012, 0.03], { by: [0, 0, 0] })]), [0.5, 0.464, 2.62], -8)
  put(bookPile("tableBooks", 9, 2), [-0.5, 0.464, 2.92], 12)
  put(group("tableVase", [moonJar(paint.celadon), branches("tableBranches", { count: 9, high: 0.4, spread: 0.24, leafLong: 0.05, seed: 6 }).pin([0.04, 0.2, 0], { by: [0, 0, 0] })]), [-0.02, 0.464, 2.66], 40)
  put(bottleVase(paint.stoneware), [1.55, 0.3667, 3.52])

  const shelf = (p, x, tier, spin = 0, z = 0) => put(p, [0.42 + x, [0.44, 0.9][tier], -0.13 + z], spin)
  shelf(bookRow("booksA", 0.36, 1), -1.1, 0, 0, 0.09)
  shelf(bowl(0.12, 0.1), -0.46, 0)
  shelf(bookRow("booksB", 0.3, 2), -0.2, 0, 0, 0.09)
  shelf(moonJar(paint.stoneware), 0.46, 0)
  shelf(bookRow("booksC", 0.38, 3), 0.72, 0, 0, 0.09)
  shelf(bottleVase(), -0.92, 1)
  shelf(bookRow("booksD", 0.34, 5), -0.66, 1, 0, 0.09)
  shelf(orb(), -0.02, 1, 30)
  shelf(bookPile("shelfPile", 6, 2), 0.44, 1, 90)
  shelf(tallVase(paint.celadon).grow(0.85), 0.92, 1)

  if (!room.plants) return
  const tree = (kind, seed, r, h, mat, k) => group("potted" + kind + seed, [pot("planter", r, h, mat), pachira(kind, seed).grow(k).pin([0, h - 0.05, 0], { by: [0, 0, 0] })])
  put(tree("tall", 31, 0.25, 0.44, paint.white, 1.35), [5.13, 0, 6.9], 150)
  put(tree("open", 23, 0.21, 0.38, paint.stoneware, 1.35), [-4.4, 0, 1.45], 200)
}
