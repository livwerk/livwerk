import { look, params, rand, solid } from "livwerk"
import Anemone from "@livwerk/reef/anemone"
import Coral from "@livwerk/reef/coral"
import Rock from "@livwerk/reef/rock"
import Shell from "@livwerk/reef/shell"
import Starfish from "@livwerk/reef/starfish"
import Urchin from "@livwerk/reef/urchin"
import Weed from "@livwerk/reef/weed"

const { seed, glow } = params({
  seed: { value: 1, min: 1, max: 99, step: 1, note: "Grows another reef" },
  glow: { value: 0, min: 0, max: 12, note: "Anemones and sea fans shine, for the deep sea" },
})
const wide = 2.7, n = 90, sand = (x, z) => 0.016 * Math.sin(z * 24 + 2.2 * Math.sin(x * 1.7) + 1.1 * Math.sin(x * 3.1 + z * 2)) + 0.05 * Math.sin(x * 1.1 + 1) * Math.cos(z * 1.3)
const pos = [], tris = []
for (let j = 0; j <= n; j++) for (let i = 0; i <= n; i++) { const u = (i / n) * 2 - 1, v = (j / n) * 2 - 1, x = wide * u * Math.sqrt(1 - (v * v) / 2), z = wide * 0.8 * v * Math.sqrt(1 - (u * u) / 2), rim = Math.max(Math.abs(u), Math.abs(v)) ** 24; pos.push([x, sand(x, z) - 0.12 * rim, z]) }
for (let j = 0; j < n; j++) for (let i = 0; i < n; i++) { const a = j * (n + 1) + i; tris.push([a, a + n + 1, a + n + 2], [a, a + n + 2, a + 1]) }
const bed = solid("sand", { pos, tris, float: true, mat: look({ name: "sea sand", color: "#d8c39a", rough: 0.95, two_sided: true, tile: 1, size: 1024, on: [{ noise: [2, 3.5], color: "#a98f66", mix: 0.5, bump: 0.25 }, { noise: [70, 110], color: "#e9dcc0", mix: 0.4 }] }) })

const on = (host, piece, left, front, sink = 0.03, follow = 0) => piece.on(host, { left, front, sink, follow, float: true, through: true })
const big = on(bed, Rock({ size: 1.5, tall: 0.62, seed: seed + 2, detail: 2.5 }), 0.55, -0.55, 0.3, 0), low = on(bed, Rock({ size: 1.1, tall: 0.45, seed: seed + 5, growth: "#8c6a2f", detail: 2 }), -0.75, -0.25, 0.14, 0), far = on(bed, Rock({ size: 1.3, tall: 0.95, seed: seed + 9, detail: 0.8 }), -0.25, -1.25, 0.3, 0)
const coral = (kind, size, color, tip, more) => Coral({ kind, size, color, tip, seed: seed + Math.round(size * 100), ...more })

on(big, coral("fan", 0.62, "#a12c52", "#ef9ab0", { glow: glow * 0.4 }), 0.18, 0.02, 0.05)
on(big, coral("table", 0.55, "#7186ad", "#e3ecf8"), -0.34, 0.12, 0.05)
on(big, coral("staghorn", 0.36, "#d9814a", "#fbe7c8"), 0.5, 0.2, 0.05)
on(big, Anemone({ size: 0.24, seed, glow }), 0.12, 0.42, 0.05, 1)
on(low, coral("brain", 0.42, "#9a8b3a", "#ded287"), -0.14, 0.08, 0.05)
on(low, coral("tube", 0.46, "#c9952a", "#f7dd84"), 0.24, -0.12, 0.06)
on(low, Anemone({ size: 0.2, color: "#7ea06a", tip: "#e8e06a", seed: seed + 4, glow }), 0.3, 0.24, 0.04, 1)
on(far, coral("staghorn", 0.5, "#8d5aa0", "#e6cdf0"), 0.05, 0.1, 0.06)
on(far, coral("fan", 0.5, "#d4842c", "#f8cf8a"), -0.35, 0.12, 0.05)
on(bed, coral("staghorn", 0.45, "#c9637a", "#f9dfe2"), -1.55, 0.35)
on(bed, coral("brain", 0.3, "#6f8a5a", "#c6d8a2"), 1.5, 0.35)
on(bed, coral("table", 0.5, "#b08a4c", "#f4e3bd"), 1.55, -0.55)
for (const [i, [x, z, size]] of [[1.95, -0.9, 1.9], [-1.75, -0.95, 1.6], [0.6, -1.65, 2.1]].entries()) on(bed, Weed({ size, many: 3, seed: seed + i }), x, z)
for (let i = 0; i < 9; i++) on(bed, Weed({ kind: "grass", size: 0.35 + 0.25 * rand(i), many: 3, color: "#6d9440", seed: seed + 20 + i }), 2.1 * Math.sin(i * 2.4 + 0.5) * (0.6 + 0.35 * rand(i + 9)), 0.1 + 1.25 * Math.cos(i * 2.4 + 0.5) * (0.6 + 0.35 * rand(i + 30)))
on(bed, Starfish({ seed, size: 0.22 }), 0.25, 0.75, 0.01)
on(bed, Starfish({ seed: seed + 3, size: 0.15, color: "#45589a", dots: "#d9def5" }), -0.5, 0.95, 0.008)
on(bed, Shell({ size: 0.13, seed }), 0.72, 1.0, 0.012)
on(bed, Shell({ kind: "whelk", size: 0.16, color: "#b0703f", seed: seed + 1 }), -0.05, 1.25, 0.012)
on(bed, Urchin({ seed }), 1.05, 0.55, 0.01)
on(bed, Urchin({ seed: seed + 1, size: 0.12 }), 1.28, 0.72, 0.01)
