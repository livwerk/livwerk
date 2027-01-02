import { rod, tube } from "livwerk"
import { walls } from "../plan.livwerk.js"
import { slats, span } from "../lib/parts.livwerk.js"
import { brass, bronze, paint, walnut } from "../stock.livwerk.js"

export const frontDoor = () => {
  const z = -8, wood = walnut.cut({ grain: "h" }).polish(0.3), metalwork = bronze.cut({ grain: "h" }).brush(0.2).polish(0.36)
  span("doorHead", [-2.704, 2.74, z - 0.1], [-0.296, 2.804, z + 0.1], metalwork)
  for (const x of [-2.704, -0.36]) span("doorPost", [x, 0, z - 0.1], [x + 0.064, 2.74, z + 0.1], metalwork)
  for (const s of [-1, 1]) {
    const a = s < 0 ? -2.638 : -1.498, b = a + 1.136
    span("doorCore", [a, 0.01, z - 0.026], [b, 2.735, z + 0.026], paint.shadow)
    for (const face of [-1, 1]) slats("doorFace", walnut, { axis: "x", at: z + face * 0.026, face, a, b, y0: 0.012, y1: 2.733, pitch: 0.162, wide: 0.157, deep: 0.014, polish: 0.32, back: paint.shadow })
    for (const face of [-1, 1]) {
      const x = -1.5 + s * 0.11, d = z + face * 0.105
      rod("pull", { radius: 0.02, height: 1.9, mat: brass }).at([x, 0.42, d])
      for (const y of [0.75, 2]) rod("pullStay", { radius: 0.011, height: 0.07, mat: brass }).lay("front").center([x, y, z + face * 0.07])
    }
  }
  void wood
}

export const innerDoors = (names = ["livingWest", "livingEast"]) => {
  for (const name of names) for (const h of walls[name].holes) {
    if (h.kind !== "door") continue
    const w = walls[name], at = w.at
    const leaf = span("doorLeaf", [at - 0.022, h.y0 + 0.006, h.a + 0.045], [at + 0.022, h.y1 - 0.045, h.b - 0.045], undefined, 0.003)
    leaf.material = walnut.cut({ grain: "h" }).polish(0.26)
    for (const [a, b, y0, y1] of [[h.a - 0.004, h.a + 0.042, h.y0, h.y1 + 0.004], [h.b - 0.042, h.b + 0.004, h.y0, h.y1 + 0.004], [h.a + 0.042, h.b - 0.042, h.y1 - 0.042, h.y1 + 0.004]]) span("casing", [at - w.t / 2 - 0.012, y0, a], [at + w.t / 2 + 0.012, y1, b], paint.frame, 0.002)
    for (const s of [-1, 1]) tube("lever", { path: [[at + s * 0.022, h.y0 + 1.02, h.a + 0.11], [at + s * 0.07, h.y0 + 1.02, h.a + 0.11], [at + s * 0.072, h.y0 + 1.02, h.a + 0.23]], radius: 0.008, curve: false, mat: brass })
  }
}
