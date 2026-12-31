import { group, look } from "livwerk"
import { fbm, grid, noise, skin, smooth, mix } from "../lib/mesh.livwerk.js"
import { span } from "../lib/parts.livwerk.js"
import { paint } from "../stock.livwerk.js"

const ramp = (t, stops) => { t = Math.max(0, Math.min(1, t)); for (let i = 1; i < stops.length; i++) if (t <= stops[i][0]) { const [a, b] = [stops[i - 1], stops[i]]; return mix(a[1], b[1], (t - a[0]) / (b[0] - a[0])) } return stops.at(-1)[1] }
const rgb = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16) / 255)
const stroke = (x, y, k) => 0.6 * (noise(x * 7 + k, y * 60) - 0.5) + 0.4 * (noise(x * 22, y * 150 + k) - 0.5)

const SCENES = {
  shoreline: (x, y) => {
    const line = 0.46 + 0.012 * (fbm(x * 3, 2) - 0.5), wash = fbm(x * 2.2, y * 5, 3) - 0.5, sky = ramp((y - line) / (1 - line) + 0.22 * wash, [[0, rgb("#e9d3b0")], [0.3, rgb("#d9c6ad")], [0.65, rgb("#9fb0b0")], [1, rgb("#6f8c97")]]), sea = ramp((line - y) / line + 0.2 * wash, [[0, rgb("#4f7680")], [0.4, rgb("#2f5a66")], [0.75, rgb("#8d8b75")], [1, rgb("#cbb48e")]])
    const c = mix(sea, sky, smooth(line - 0.004, line + 0.004, y)), foam = smooth(0.62, 0.72, noise(x * 5, y * 40)) * smooth(line, 0.1, y) * 0.5
    return mix(c, rgb("#efe7d6"), foam).map((v) => v * (1 + 0.32 * stroke(x, y, 1)))
  },
  strata: (x, y) => {
    let c = rgb("#e8dfce")
    for (const [cx, cy, rx, ry, tone] of [[0.62, 0.66, 0.36, 0.23, "#1f3d38"], [0.33, 0.36, 0.27, 0.21, "#b06a3a"], [0.7, 0.27, 0.2, 0.15, "#c9a45c"], [0.22, 0.76, 0.12, 0.12, "#8f9a86"], [0.47, 0.52, 0.09, 0.32, "#2c2a28"]]) {
      const w = 0.09 * (fbm(x * 4 + cx * 9, y * 4, 5) - 0.5), q = Math.hypot((x - cx + w) / rx, (y - cy + w) / ry)
      c = mix(c, rgb(tone), 0.94 * smooth(1.02, 0.97, q + 0.02 * noise(x * 60, y * 60)))
    }
    return c.map((v) => v * (1 + 0.26 * stroke(x, y, 7)))
  },
}

export default (name, scene, w, h, { wood, thick = 0.022 } = {}) => {
  const n = Math.round(w * 190), k = Math.round(h * 190), face = SCENES[scene], g = 0.008, d = 0.046, z = 0.034, W = w + 2 * g, H = h + 2 * g
  const canvas = skin("canvas", grid(n, k, (u, v) => [(0.5 - u) * w, (v - 0.5) * h, z + 0.0016 * stroke(u, v, 3)], { flip: true, uv: (u, v) => [u * w, v * h], color: (u, v) => face(u, v) }), look({ name: "oilPaint", color: "#ffffff", rough: 0.62 }), 60)
  const bar = (id, a, b, grain) => { const p = span(id, a, b); p.material = wood.cut({ grain }).polish(0.3); return p }
  return group(name, [canvas, span("canvasSide", [-w / 2, -h / 2, 0.008], [w / 2, h / 2, z - 0.002], paint.white), span("back", [-W / 2, -H / 2, 0.003], [W / 2, H / 2, 0.008], paint.shadow, 0),
    ...[-1, 1].flatMap((s) => [bar("stile", [(s * (W + thick)) / 2 - thick / 2, -H / 2 - thick, 0], [(s * (W + thick)) / 2 + thick / 2, H / 2 + thick, d], "h"), bar("rail", [-W / 2, (s * (H + thick)) / 2 - thick / 2, 0], [W / 2, (s * (H + thick)) / 2 + thick / 2, d], "w")])])
}
