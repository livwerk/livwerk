import { budget, look, params } from "livwerk"
import Basin from "@livwerk/garden/basin"
import Bridge from "@livwerk/garden/bridge"
import Cherry from "@livwerk/garden/cherry"
import Fence from "@livwerk/garden/fence"
import { flat } from "@livwerk/garden/flat"
import PaperLantern from "@livwerk/garden/paper-lantern"
import { lying } from "@livwerk/garden/petals"
import Pond, { shore } from "@livwerk/garden/pond"
import Rock from "@livwerk/garden/rock"
import StoneLantern from "@livwerk/garden/stone-lantern"

const { light, bloom } = params({
  light: { value: 9, min: 0, max: 30, note: "Light of the lanterns" },
  bloom: { value: 1, min: 0, max: 1.5, note: "Blossoms of the cherry tree" },
})
const size = 3.6, seed = 2, edge = Array.from({ length: 72 }, (_, i) => { const a = (i / 72) * 2 * Math.PI, k = 1 + 0.03 * Math.sin(3 * a) + 0.02 * Math.sin(5 * a + 1); return [4.9 * k * Math.sin(a), -3.9 * k * Math.cos(a)] })
const moss = look({ name: "moss", color: "#5d7336", rough: 1, tile: 1.2, size: 2048, on: [{ noise: [320, 420], color: "#7d8d48", mix: 0.5, bump: 8 }, { noise: [12, 18], color: "#46592a", mix: 0.5, bump: 1.6 }, { noise: [3.9, 6], color: "#8a9a55", mix: 0.35, bump: 0.5 }] })
const px = 0.55, pz = 0.7
export const lawn = flat("moss", edge, 0, { depth: 0.5, round: 0.09, holes: [shore({ size, seed, grow: 0.03 }).map(([x, z]) => [x + px, z + pz])], mat: moss })
Pond({ size, seed }).pin([px, -0.06, pz], { by: [0, 0, 0] })

export const tree = Cherry({ bloom, height: 4.8, lean: -0.55, seed: 4 }).at([2.5, 0, -1.7])
StoneLantern({ power: light }).at([-2.6, 0, -0.9], { spin: 12 })
StoneLantern({ low: true, height: 0.72, power: light }).at([3.1, 0, 1.55], { spin: -20 })
Bridge({ span: 3, width: 0.95, rise: 0.42, rail: 0.5 }).at([0.45, -0.02, 0.75], { spin: 90 })
Basin({}).at([-3.3, 0, 1.15], { spin: 35 })
for (const [x, z, spin] of [[-2.35, -2.9, 14], [-0.5, -3.18, 2]]) Fence({ length: 1.84 }).at([x, 0, z], { spin })
for (const [i, [x, z, s]] of [[-3.55, 2.2, 0.5], [-2.9, 2.35, 0.42], [-2.35, 1.9, 0.46], [-1.95, 2.45, 0.4], [-2.3, 0.2, 0.44], [-2.75, -0.15, 0.4]].entries()) Rock({ size: s, tall: 0.26, seed: i + 3, moss: 0.3 }).at([x, -0.07, z], { spin: 60 * i, float: true })
for (const [i, [x, z, s, tall]] of [[-1.45, -1.9, 0.8, 0.85], [-0.85, -1.75, 0.5, 0.55], [3.7, 0.3, 0.7, 0.7]].entries()) Rock({ size: s, tall, seed: i + 21 }).at([x, -0.1, z], { spin: 80 * i, float: true })
for (const [x, y, z] of [[1.5, 3.05, -1.05], [0.75, 2.95, -1.55]]) PaperLantern({ drop: 0.85, power: light / 6 }).pin([x, y, z], { by: [0, 0, 0] })
lying("petals", { on: lawn.top, count: 1400, clump: 0.4, seed: 7, avoid: [{ path: [[px - 0.9, pz], [px + 0.9, pz]], width: 3.1 }] })
budget({ file: "20MB" })
