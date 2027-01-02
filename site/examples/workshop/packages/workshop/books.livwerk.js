import { book, cosd, group, look, mm, sind, tube, words } from "livwerk"
import { DETAIL } from "./skins.js"

export const part = {
  name: "Stack of old books",
  provide: "goods.books",
  note: "Leather bindings with raised bands and gilt titles. The top cover lies level at the given height",
  params: {
    width: { value: 0.102, min: 0.07, max: 0.25, unit: "m", note: "From spine to fore edge" },
    length: { value: 0.134, min: 0.09, max: 0.35, unit: "m" },
    height: { value: 0.19, min: 0.02, max: 0.6, unit: "m", note: "Of the whole stack" },
    titles: { value: ["CLOCKS", "TIDES", "WHEELS", "SPRINGS", "STARS"], note: "One book each, from below" },
    colors: { value: ["#4a1713", "#173033", "#69431a", "#1d2242", "#532a17"], note: "Leather, repeated as needed" },
    shares: { value: [1.18, 0.92, 1.1, 0.82, 0.98], note: "Relative thickness" },
    turns: { value: [-86, 95, -99, -77, -91], note: "Degrees, 0 turns the spine to the left" },
    detail: DETAIL,
    gilt: { value: { name: "gilt", color: "#c99b47", metal: 1, rough: 0.38 }, role: "gilt" },
  },
}

const BOARD = 2.2, ROUND = 0.55, BANDS = 3
const leather = (color, size) => look({ name: "old leather " + color, color, rough: 0.58, tile: 0.1, size, on: [{ noise: [2.2, 3], color: "#1c100a", mix: 0.3, bump: 0.16 }, { noise: [34, 50], color: "#1a0f0a", mix: 0.34 }, { edge: 1.6, color: "#9a6a42", mix: 0.45 }] })
const paper = look({ name: "old pages", color: "#dcc9a0", rough: 0.95, tile: 0.045, size: 512, on: [{ noise: [1, 60], color: "#9c8153", mix: 0.5, bump: 0.05 }, { noise: [18, 26], color: "#b8955c", mix: 0.35 }] })

export default ({ width, length, height, titles, colors, shares, turns, detail, gilt }) => {
  const pick = (list, i) => list[i % list.length], sum = titles.reduce((s, _, i) => s + pick(shares, i), 0)
  const bend = detail >= 0.7 ? 7 : 3
  let low = 0
  return group("books", titles.map((title, i) => {
    const thick = (height * pick(shares, i)) / sum, y = low, turn = pick(turns, i), wide = width * (1 + 0.05 * sind(i * 137)), long = length * (1 + 0.04 * cosd(i * 97))
    low += thick
    const leaves = (thick - mm(2 * BOARD)) * 1000, sheets = Math.round(leaves / 0.13), sag = ROUND * 0.24 * thick, back = wide / 2 - sag
    const volume = book("volume", { width: wide, height: long, sheets, paper: leaves / sheets, board: BOARD, round: ROUND, square: 2.6, bands: BANDS, lift: 0.8, seed: i + 3, cover: leather(pick(colors, i), detail >= 0.7 ? 1024 : 512), pages: paper, band: look({ color: "#a8832f", rough: 0.7 }) })
    const strip = (name, at, tall, reach, out, mat) => tube(name, { path: Array.from({ length: bend * 2 + 1 }, (_, k) => { const a = reach * (k / bend - 1); return [(thick / 2 + out) * sind(a), at, back + (sag + out) * cosd(a)] }), up: [0, 1, 0], curve: false, section: [[-mm(0.25), -tall / 2], [mm(0.25), -tall / 2], [mm(0.25), tall / 2], [-mm(0.25), tall / 2]], mat })
    const panel = long / (BANDS + 1), at = panel * 2.5, size = Math.min(thick * 0.2, (panel * 0.6) / (title.length * 0.74))
    const rules = Array.from({ length: BANDS }, (_, k) => [-1, 1].map((s) => strip("rule", panel * (k + 1) + s * mm(4), mm(0.6), 62, mm(0.05), gilt))).flat()
    const trim = [strip("label", at, panel * 0.68, 40, mm(0.1), look({ name: "label leather", color: "#2a1410", rough: 0.5 })), ...rules, words("title", title, { size, depth: mm(0.5), mat: gilt }).center([0, at, back + sag + mm(0.35)], { lean: { left: 90 }, through: true })]
    return group("book", [volume, ...trim], { key: i + 1, through: true }).frame({ at: [(-sind(turn) * long) / 2, y + thick / 2, (-cosd(turn) * long) / 2], up: [sind(turn), 0, cosd(turn)], front: [cosd(turn), 0, -sind(turn)] }).physics({ density: 700, friction: 0.5 })
  }))
}
