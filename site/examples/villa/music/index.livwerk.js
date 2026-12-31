import { group } from "livwerk"
import { ceiling, storey } from "../plan.livwerk.js"
import { pot } from "../living/ceramics.livwerk.js"
import { drape, linenDrape, rug } from "../living/textiles.livwerk.js"
import painting from "../living/art.livwerk.js"
import settee from "../living/settee.livwerk.js"
import pachira from "../plants/pachira.livwerk.js"
import { paint, walnut } from "../stock.livwerk.js"

export const upperDrapes = () => {
  const hang = (name, a, b, seed) => drape(name, { a: [a, 7.62], b: [b, 7.62], y0: storey + 0.006, y1: storey + ceiling - 0.03, open: 0.7, mat: linenDrape, seed })
  hang("bedroomWest", -11.62, -8.5, 31); hang("bedroomEast", -5.38, -8.5, 32); hang("studioWest", 6.42, 9.5, 33); hang("studioEast", 12.6, 9.5, 34)
}

export default () => {
  const put = (p, at, spin = 0) => p.pin(at, { by: [0, 0, 0], spin }), hang = (name, a, b, seed) => drape(name, { a, b, y0: 0.006, y1: ceiling - 0.03, open: 0.6, mat: linenDrape, seed })
  hang("musicWest", [-11.62, 7.62], [-8.5, 7.62], 41)
  hang("musicEast", [-5.38, 7.62], [-8.5, 7.62], 42)
  put(rug("musicRug", 3.6, 2.6, { color: "#a8795c", edge: "#85563c" }), [-8.7, 0.001, 4.4])
  put(settee("musicSettee", 2.1, 0.92, 2, 88), [-8.7, 0, 1.0])
  put(painting("musicPainting", "shoreline", 1.6, 1.05, { wood: walnut }), [-8.7, 1.75, 0.09])
  put(group("musicPlant", [pot("planter", 0.23, 0.42, paint.stoneware), pachira("tall", 12).grow(1.2).pin([0, 0.37, 0], { by: [0, 0, 0] })]), [-11.2, 0, 0.8], 60)
}
