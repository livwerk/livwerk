import { cosd, cyl, group, lathe, mm, rand, sind } from "livwerk"
import { beads, boxes } from "./merge.js"
import { brass, glass, iron } from "./skins.js"

export const part = {
  name: "Parts jar",
  provide: "goods.jar",
  note: "Glass jar with a lid, filled with brass balls, pins or nothing",
  error: 0.3,
  params: {
    radius: { value: 0.045, min: 0.025, max: 0.12, unit: "m" },
    height: { value: 0.13, min: 0.06, max: 0.35, unit: "m" },
    fill: { value: 0.5, min: 0, max: 0.85 },
    goods: { value: "balls", note: "balls or pins" },
    seed: { value: 1, min: 1, max: 999, step: 1 },
  },
  physics: { mass: 0.4 },
}

const turned = (a) => [[cosd(a), 0, -sind(a)], [0, 1, 0], [sind(a), 0, cosd(a)]]

export default ({ radius: r, height: h, fill, goods, seed }) => {
  if (!["balls", "pins"].includes(goods)) throw new Error("goods expects balls or pins, got " + goods)
  const w = mm(2.5), neck = h * 0.84, pots = [[0, 0], [r, 0], [r, neck * 0.86], [r * 0.82, neck], [r * 0.82, h * 0.9], [r * 0.82 - w, h * 0.9], [r * 0.82 - w, neck], [r - w, neck * 0.86], [r - w, w * 2], [0, w * 2]]
  const size = goods === "balls" ? r * 0.17 : r * 0.07, top = w * 2 + fill * neck * 0.86, list = []
  for (let y = w * 2 + size, k = 0; y < top; y += size * (goods === "balls" ? 1.62 : 2.3), k++) {
    const rings = goods === "balls" ? [0.42, 0.78] : [0.2, 0.45]
    for (const [j, q] of rings.entries()) { if (!j && y + size * 2.4 < top) continue; const far = (r - w - size) * q / 0.78 * (goods === "balls" ? 1 : 0.9), n = Math.max(1, Math.floor((2 * Math.PI * far) / (size * (goods === "balls" ? 2.1 : 9)))); for (let i = 0; i < n; i++) { const a = ((i + 0.5 * (k % 2)) / n) * 2 * Math.PI + 0.3 * rand(seed + k * 7 + j); list.push({ at: [Math.sin(a) * far, y, Math.cos(a) * far], radius: size, size: [r * 0.72, size * 1.6, size * 1.6], axes: turned(goods === "pins" ? 360 * rand(seed + k * 31 + i * 3 + j) : 0) }) } }
  }
  return group("jar", [
    lathe("glass", { profile: pots, mat: { ...glass, ior: 1.45, clear: 0.95 } }), ...(list.length && fill ? [goods === "balls" ? beads("beads", list, brass) : boxes("pins", list, iron)] : []),
    cyl("lid", { radius: r * 0.9, height: h * 0.13, round: mm(3), mat: brass }).center([0, h * 0.945, 0]),
  ])
}
