import { cosd, cyl, group, lathe, look, rod, sind, torus, tube } from "livwerk"
import { curve2, dice, grid, noise, skin, turned } from "../lib/mesh.livwerk.js"
import { brassTurned, paint } from "../stock.livwerk.js"

const vessel = (name, outer, mat, { wall = 0.004, segs = 96, ribs = 0 } = {}) => {
  const out = curve2(outer, 10), inner = [...out].reverse().filter(([, y]) => y > out[0][1] + wall * 2).map(([r, y]) => [Math.max(0.001, r - wall), y]), line = [[0.001, out[0][1]], ...out, [out.at(-1)[0] - wall / 2, out.at(-1)[1] + wall * 0.4], ...inner, [0.001, out[0][1] + wall * 2]], m = turned(line, { segs: ribs ? ribs * 8 : segs })
  if (ribs) m.pos = m.pos.map(([x, y, z], i) => { const row = Math.floor(i / (ribs * 8 + 1)), k = row > 0 && row <= out.length ? 1 + 0.045 * (Math.abs(cosd((Math.atan2(x, z) * 90 * ribs) / Math.PI)) - 0.5) : 1; return [x * k, y, z * k] })
  return skin(name, m, mat, 50)
}
export const bottleVase = (mat = paint.celadon) => vessel("bottleVase", [[0.05, 0], [0.062, 0.006], [0.098, 0.07], [0.104, 0.13], [0.07, 0.2], [0.03, 0.25], [0.024, 0.31], [0.031, 0.345]], mat)
export const moonJar = (mat = paint.porcelain) => vessel("moonJar", [[0.055, 0], [0.066, 0.006], [0.12, 0.07], [0.137, 0.135], [0.118, 0.205], [0.066, 0.252], [0.06, 0.268]], mat)
export const tallVase = (mat = paint.stoneware) => vessel("tallVase", [[0.045, 0], [0.052, 0.004], [0.07, 0.1], [0.082, 0.24], [0.074, 0.34], [0.05, 0.39], [0.056, 0.415]], mat, { ribs: 22 })
export const bowl = (r = 0.14, h = 0.07, mat = paint.stoneware) => vessel("bowl", [[r * 0.4, 0], [r * 0.45, 0.004], [r * 0.8, h * 0.35], [r * 0.97, h * 0.8], [r, h]], mat)
export const pot = (name, r, h, mat = paint.terracotta) => {
  const body = vessel("pot", [[r * 0.62, 0], [r * 0.68, 0.006], [r * 0.82, h * 0.4], [r * 0.95, h * 0.85], [r * 0.99, h * 0.94], [r * 1.03, h * 0.955], [r * 1.03, h]], mat, { wall: 0.014 })
  const earth = skin("earth", grid(60, 14, (u, v) => { const a = u * 360, q = r * 0.95 * v; return [q * sind(a), h - 0.045 + 0.018 * (1 - v) + 0.014 * (noise(q * sind(a) * 40, q * cosd(a) * 40, 3) - 0.5), q * cosd(a)] }, { flip: true }), paint.soil, 30)
  return group(name, [body, earth])
}
export const cupSet = () => {
  const cup = () => group("cup", [vessel("saucer", [[0.03, 0], [0.045, 0.002], [0.064, 0.01]], paint.porcelain, { wall: 0.002 }), group("body", [vessel("cupBody", [[0.02, 0], [0.024, 0.002], [0.034, 0.018], [0.0385, 0.05]], paint.porcelain, { wall: 0.0022 }), tube("ear", { path: [[0.034, 0.041, 0], [0.052, 0.042, 0], [0.057, 0.028, 0], [0.047, 0.014, 0], [0.032, 0.013, 0]], radius: 0.0028, mat: paint.porcelain }), lathe("coffee", { profile: [{ radius: 0, height: 0.0405 }, { radius: 0.0345, height: 0.0405 }, { radius: 0.0345, height: 0.0415 }, { radius: 0, height: 0.0415 }], mat: look({ name: "coffee", color: "#2a160c", rough: 0.08 }) })]).at([0, 0.006, 0])])
  return [cup(), cup()]
}
export const candle = () => group("candle", [vessel("glassCup", [[0.034, 0], [0.036, 0.002], [0.037, 0.085]], look({ name: "smokedGlass", color: "#6a4c34", rough: 0.05, alpha: 0.45, two_sided: true }), { wall: 0.0022 }), cyl("wax", { radius: 0.0325, height: 0.052, mat: look({ name: "wax", color: "#efe4cc", rough: 0.45, soft: 0.4 }) }).at([0, 0.004, 0]), rod("wick", { radius: 0.001, height: 0.012, mat: paint.shadow }).at([0, 0.055, 0])])
export const orb = () => { const r = dice(2), s = 0.05 + 0.0 * r(); return group("orb", [torus("ringA", { radius: s, tube: 0.006, mat: brassTurned }).center([0, s, 0]), torus("ringB", { radius: s, tube: 0.006, mat: brassTurned }).lay("front").center([0, s, 0])]) }
