import { cyl, group, mm, rod } from "livwerk"
import { bamboo, cedar as brown, cord } from "./skins.js"

export const part = {
  name: "Bamboo fence",
  provide: "garden.fence",
  note: "Upright canes on two rails between cedar posts. Runs along x, starts on the ground",
  params: {
    length: { value: 1.8, min: 0.6, max: 8, unit: "m" },
    height: { value: 1.1, min: 0.4, max: 2.4, unit: "m" },
    gap: { value: 0.09, min: 0.035, max: 0.3, unit: "m", note: "From cane to cane" },
  },
  goals: { clear: { by: "length", note: "Clear length between the posts" } },
  physics: { density: 600 },
}

export default ({ length, height, gap }) => {
  const green = bamboo(), cedar = brown(), posts = Math.max(2, Math.round(length / 1.8) + 1), rail = [0.24, 0.78]
  const xs = Array.from({ length: posts }, (_, i) => (i / (posts - 1) - 0.5) * (length - mm(90))), n = Math.floor((length - mm(110)) / gap)
  const stakes = xs.map((x, i) => cyl("post", { key: i + 1, radius: mm(42), height: height * 1.06 + 0.2, round: mm(6), mat: cedar }).at([x, -0.2, 0]))
  const rails = rail.map((k, i) => rod("rail", { key: i + 1, radius: mm(17), height: length - mm(60), mat: green }).lay("left").center([0, height * k, mm(0)]))
  const canes = Array.from({ length: n }, (_, i) => {
    const x = (i - (n - 1) / 2) * gap, high = height * (i % 2 ? 0.94 : 1)
    return xs.some((p) => Math.abs(p - x) < mm(56)) ? [] : [cyl("cane", { key: i + 1, radius: mm(12.5), height: high, round: mm(3), mat: green }).at([x, 0, mm(29)]), ...rail.map((k, j) => cyl("tie", { key: i * 2 + j + 1, radius: mm(14.5), height: mm(11), round: mm(4), mat: cord }).center([x, height * k, mm(28)]))]
  }).flat()
  return group("fence", [...stakes, ...rails, ...canes]).measure("clear", xs[1] - xs[0] - mm(84))
}
