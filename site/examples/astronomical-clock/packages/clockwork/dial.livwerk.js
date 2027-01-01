import { cosd, cyl, group, lathe, mm, plate, sind, words } from "livwerk"

const ROMAN = ["XII", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI"]

export const part = {
  name: "Chapter ring",
  provide: "clock.dial",
  note: "An open ring, so the wheels behind it stay visible",
  params: {
    radius: { value: 0.064, min: 0.02, max: 1.2, unit: "m", note: "Outer radius" },
    width: { value: 0.35, min: 0.15, max: 0.6, note: "Share of the radius taken by the ring" },
    numerals: { value: "roman", of: ["roman", "arabic", "none"] },
    enamel: { value: { color: "#f3ecdb", rough: 0.22, coat: 0.8, coat_rough: 0.05 }, role: "enamel" },
    ink: { value: { color: "#1b1d22", rough: 0.35 }, role: "ink" },
    brass: { value: { color: "#d8a64c", metal: 1, rough: 0.2 }, role: "wheel" },
  },
  physics: { density: 4200 },
}

export default ({ radius, width, numerals, enamel, ink, brass }) => {
  const inner = radius * (1 - width), deep = radius * 0.03, face = deep
  const ring = lathe("ring", { profile: [[inner, 0], [radius, 0], [radius, deep * 0.7], [radius - deep * 0.4, deep], [inner + deep * 0.4, deep], [inner, deep * 0.7], [inner, 0]], mat: enamel }).lay("front")
  const band = (name, at, wide) => lathe(name, { profile: [[at - wide, deep * 0.2], [at + wide, deep * 0.2], [at + wide, deep * 1.15], [at, deep * 1.5], [at - wide, deep * 1.15], [at - wide, deep * 0.2]], mat: brass }).lay("front")
  const marks = Array.from({ length: 60 }, (_, i) => {
    const long = i % 5 ? radius * 0.03 : radius * 0.055, wide = i % 5 ? radius * 0.005 : radius * 0.013, a = i * 6, out = radius * 0.945
    const at = (r, w) => [-r * sind(a) - w * cosd(a), r * cosd(a) - w * sind(a)]
    return plate("mark", { outline: [at(out - long, -wide), at(out - long, wide), at(out, wide), at(out, -wide)], depth: deep * 0.16, round: 0, mat: ink, key: i }).center([-(out - long / 2) * sind(a), (out - long / 2) * cosd(a), face + deep * 0.08])
  })
  const mid = (inner + radius * 0.885) / 2, size = (radius * 0.885 - inner) * (numerals === "roman" ? 0.68 : 0.62)
  const figures = numerals === "none" ? [] : ROMAN.map((roman, i) => {
    const a = i * 30, text = numerals === "roman" ? roman : String(i || 12)
    const low = numerals === "roman" && a > 90 && a < 270
    return words("numeral", { text, size: size * (text.length > 3 ? 0.86 : 1), depth: deep * 0.16, mat: ink, key: i || 12 })
      .center([0, 0, 0]).frame({ at: [-mid * sind(a), mid * cosd(a), face + deep * 0.08], up: numerals === "roman" ? [-sind(a + (low ? 180 : 0)), cosd(a + (low ? 180 : 0)), 0] : [0, 1, 0], front: [0, 0, 1] })
  })
  return group("dial", [ring, band("outer band", radius, deep * 0.5), band("inner band", inner, deep * 0.4), marks, figures], { spots: { back: [0, 0, 0] } })
}
