import { cyl, group, lathe, limb, mat, mm, rod, tube } from "livwerk"
import { bamboo, cord, stone, timber } from "./skins.js"

export const part = {
  name: "Water basin",
  provide: "garden.basin",
  note: "A hollowed stone, a bamboo spout and a ladle. The water runs while flow is above 0",
  params: {
    radius: { value: 0.3, min: 0.18, max: 0.6, unit: "m" },
    height: { value: 0.42, min: 0.2, max: 0.8, unit: "m" },
    flow: { value: 1, min: 0, max: 2, note: "Thickness of the stream" },
    ladle: { value: true },
    moss: { value: 0.6, min: 0, max: 1 },
  },
  physics: { density: 2600 },
}

export default ({ radius: r, height: h, flow, ladle, moss }) => {
  const skin = stone("#82817a", moss), green = bamboo(), deep = h * 0.42, level = h - mm(16)
  const bowl = lathe("basin", { profile: [[0, 0], [r * 0.82, 0], [r * 0.95, h * 0.16], [r, h * 0.55], [r * 0.94, h * 0.93], [r * 0.87, h], [r * 0.72, h], [r * 0.67, h - mm(18)], [r * 0.58, h - deep * 0.7], [r * 0.3, h - deep], [0, h - deep]], mat: skin })
  const water = lathe("water", { profile: [[0, h - deep + mm(0.5)], [r * 0.3, h - deep + mm(0.5)], [r * 0.578, h - deep * 0.7], [r * 0.668, level], [0, level]], mat: mat.water() })
  const back = -r * 1.25, high = h + 0.34, tip = [0, h + 0.2, -r * 0.18]
  const post = cyl("post", { radius: mm(36), height: high, mat: green }).at([0, 0, back])
  const nodes = [0.3, 0.62, 0.93].map((k) => cyl("node", { radius: mm(38.5), height: mm(9), round: mm(4), mat: green }).center([0, high * k, back]))
  const spout = rod("spout", { radius: mm(17), height: r * 1.25 + mm(20), mat: green }).lay("front").center([0, h + 0.22, back / 2 - mm(10)], { lean: { front: 6 } }), lash = [0, 1, 2].map((i) => cyl("lashing", { radius: mm(38.5), height: mm(6), round: mm(3), mat: cord }).center([0, h + 0.2 + mm(i * 7 - 40), back]))
  const thin = mm(4.5) * Math.sqrt(flow), stream = flow ? [tube("stream", { path: [[tip[0], tip[1] + mm(4), tip[2] + mm(6)], [0, tip[1] - mm(10), tip[2] + mm(26)], [0, (tip[1] + level) / 2, tip[2] + mm(44)], [0, level - mm(6), tip[2] + mm(54)]], radius: thin, curve: true, mat: mat.water() })] : []
  const scoop = ladle ? (() => {
    const x = r * 0.42, y = h + mm(12)
    return [group("ladle", [
      lathe("cup", { profile: [[0, 0], [mm(33), 0], [mm(35), mm(58)], [mm(32), mm(58)], [mm(30), mm(4)], [0, mm(4)]], mat: timber() }).at([x, h - mm(2), r * 0.1], { float: true, by: "origin" }), limb("handle", { path: [[x, y + mm(22), r * 0.1 + mm(30)], [x * 1.02, y + mm(22), r * 0.6], [x * 1.05, y + mm(16), r * 1.35]], radius: mm([6, 6, 7]), mat: timber() }),
    ])]
  })() : []
  return group("basin", [bowl, water, post, ...nodes, spout, ...lash, ...stream, ...scoop])
}
