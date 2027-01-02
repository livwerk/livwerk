import { budget, furniture, mat as materials, mm, params } from "livwerk"
import Blocks from "@livwerk/workshop/blocks"
import Books from "@livwerk/workshop/books"
import Curtain from "@livwerk/workshop/curtain"
import Cushion from "@livwerk/workshop/cushion"
import GearBox from "@livwerk/workshop/gear-box"
import Glass from "@livwerk/workshop/glass"
import Jar from "@livwerk/workshop/jar"
import Pendant from "@livwerk/workshop/pendant"
import Room from "@livwerk/workshop/room"
import Shelf from "@livwerk/workshop/shelf"
import Tools from "@livwerk/workshop/tools"
import Workbench from "@livwerk/workshop/workbench"

const { width, lamps, curtain, detail } = params({
  width: { value: 5.2, min: 4.8, max: 7, unit: "m", note: "Width of the room" },
  lamps: { value: 14, min: 0, max: 40, note: "Light of the lamps" },
  curtain: { value: 0.32, min: 0.15, max: 1, note: "1 closes the curtain" },
  detail: { value: 0.35, min: 0.1, max: 1, note: "1 for close-ups of the things on the bench" },
})
budget({ file: "18MB" })
const depth = 3.6, back = -depth / 2, x = (width - 0.3) / 4
Room({ width, depth, windows: 2 })
export const bench = Workbench({ width: 2, depth: 0.85 }).at([x - 0.05, 0, back + 0.46])
Curtain({ width: 1.5, height: 1.42, closed: curtain }).pin([x, 1.04, back], { by: [0, 0, 0] })
Tools({ width: 1 }).pin([0.02, 1.2, back], { by: [0, 0, 0] })
furniture.stool({ height: 0.62, mat: materials.ash({ finish: "oiled" }) }).at([x - 0.5, 0, -0.45], { spin: 20 })
for (const at of [x + 0.5, x - 0.6]) Pendant({ drop: 0.56, power: lamps }).pin([at, 2.6, back + 0.75], { by: [0, 0, 0] })

const top = bench.inner("bench top")
export const on = ([left, up, front]) => [x - 0.05 + left, 0.9 + up, back + 0.48 + front]
GearBox({ detail }).at(on([-0.52, 0, 0.12]), { spin: -14 })
Books({ detail }).at(on([-0.195, 0, 0.035]))
Cushion({ detail }).at(on([-0.3, 0, 0.27]))
export const water = Glass({ fill: 0.82 }).on(Blocks().at(on([0.372, 0, 0.055])))
Jar({ goods: "balls", fill: 0.6, radius: 0.05, seed: 9 }).on(top, { left: 0.86, back: 0.22 })
Jar({ goods: "pins", fill: 0.5, height: 0.1, seed: 4 }).on(top, { left: 0.76, back: 0.1 })

const shelf = { width: 1.3, tiers: 3, step: 0.32, low: 1, z: -0.75 }
Shelf({ width: shelf.width, tiers: shelf.tiers, step: shelf.step }).pin([width / 2, shelf.low, shelf.z], { by: [0, 0, 0], spin: -90 })
const jars = [[0, -0.48, "balls", 0.7], [0, -0.34, "pins", 0.5], [0, -0.2, "balls", 0.3], [1, 0.1, "pins", 0.8], [1, 0.26, "balls", 0.5], [2, -0.4, "balls", 0.2]]
jars.forEach(([tier, along, goods, fill], i) => Jar({ goods, fill, seed: i + 1, height: 0.13 + 0.03 * (i % 3) }).at([width / 2 - 0.13, shelf.low + shelf.step * tier + mm(28), shelf.z + along]))
