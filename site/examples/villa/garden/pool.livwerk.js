import { group, look } from "livwerk"
import { grid, noise, skin } from "../lib/mesh.livwerk.js"
import { planks, span } from "../lib/parts.livwerk.js"
import { deck, pool } from "../plan.livwerk.js"
import { paving } from "../shell/floors.livwerk.js"
import { paint, plankLook, travertine } from "../stock.livwerk.js"

const sunned = travertine.with({ color: "#8f8574", dark: "#6b604f", pale: "#a79d8b" })

export default () => {
  const { x0, x1, z0, z1, depth, water } = pool, y = deck.y, w = 0.5
  span("deckBase", [deck.x0, -0.3, deck.z0], [deck.x1, y - 0.022, z0 - w], paint.shadow, 0)
  paving("deckPaving", sunned, { x0: deck.x0, x1: deck.x1, z0: deck.z0, z1: z0 - w, y, size: 0.9, gap: 0.004, polish: 0.42, seed: 17, mm: 2 })
  const coping = (name, a, b, c, d, seed) => paving(name, sunned, { x0: a, x1: b, z0: c, z1: d, y: y + 0.004, thick: 0.05, size: 0.5, gap: 0.004, polish: 0.42, seed, mm: 2 })
  coping("copingNorth", x0 - w, x1 + w, z0 - w, z0, 18)
  coping("copingWest", x0 - w, x0, z0, z1, 19)
  coping("copingEast", x1, x1 + w, z0, z1, 20)
  const mosaic = look({ name: "poolMosaic", color: "#2c7f86", rough: 0.25, coat: 0.4, tile: 0.8, on: [{ grid: 24, gap: 1.6, color: "#9fc3bf", vary: 0.3 }, { noise: 90, color: "#5aa9a8", mix: 0.4 }] })
  const wall = (name, a, b) => span(name, a, b, mosaic, 0)
  wall("poolFloor", [x0 - 0.2, -depth - 0.2, z0 - 0.2], [x1 + 0.2, -depth, z1 + 0.2])
  wall("poolNorth", [x0 - 0.2, -depth, z0 - 0.2], [x1 + 0.2, y - 0.05, z0])
  wall("poolWest", [x0 - 0.2, -depth, z0], [x0, y - 0.05, z1])
  wall("poolEast", [x1, -depth, z0], [x1 + 0.2, y - 0.05, z1])
  wall("poolLip", [x0 - 0.2, -4, z1], [x1 + 0.2, water - 0.012, z1 + 0.24])
  group("poolSteps", [0, 1, 2].map((i) => wall("step", [x0, -depth + 0.36 * i, z0], [x0 + 0.9 - i * 0.3, -depth + 0.36 * (i + 1), z1])))
  const surface = grid(400, 170, (u, v) => { const x = x0 + (x1 - x0) * u, z = z1 + 0.235 - (z1 + 0.235 - z0) * v, k = 0.5; return [x, water + 0.012 * k * (noise(x * 1.7, z * 2.3, 1) - 0.5) + 0.006 * k * (noise(x * 5.1 + z, z * 6.3, 4) - 0.5), z] }, { uv: (u, v) => [u * 16, v * 6.7] })
  skin("poolWater", surface, look({ name: "poolWater", color: "#0f5c66", rough: 0.03, alpha: 0.34 }), 180)
  const side = (name, a, b, seed) => { span(name + "Bed", [a, -0.3, z0 - w], [b, y - 0.024, z1 + 0.4], paint.shadow, 0); planks(name, plankLook.teak, { x0: a, x1: b, z0: z0 - w, z1: z1 + 0.4, y0: y - 0.018, y1: y, wide: 0.128, gap: 0.006, long: 3.2, dir: "z", seed }) }
  side("sunDeckEast", x1 + w, deck.x1, 21)
  side("sunDeckWest", deck.x0, x0 - w, 23)
}
