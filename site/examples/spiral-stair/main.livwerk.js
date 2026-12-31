import { cosd, cyl, look, params, sind, slab, tube } from "livwerk"

const { steps, rise, turn, radius, timber } = params({
  steps: { value: 16, min: 8, max: 30, step: 1, note: "Number of treads" },
  rise: { value: 0.18, min: 0.14, max: 0.21, unit: "m", note: "Height of each step" },
  turn: { value: 24, min: 14, max: 36, unit: "deg", note: "Angle between treads" },
  radius: { value: 0.95, min: 0.7, max: 1.4, unit: "m", note: "Outer radius" },
  timber: { value: "#c08a58", note: "Tread color" },
})
const iron = look({ color: "#2a3338", metal: 0.6, rough: 0.42 })
const oak = look({ color: timber, rough: 0.5, each: { color: 0.05 } })
const core = 0.055, rail = 0.9, out = radius - 0.05
const polar = (r, deg, y) => [r * sind(deg), y, r * cosd(deg)]

const foot = cyl("foot", { radius: 0.2, height: 0.02, round: 0.004, mat: iron })
cyl("column", { radius: core, height: steps * rise + rail, mat: iron }).on(foot)

const half = turn * 0.6
const outline = [[-0.03, core], [0.03, core], ...[1, 0.5, 0, -0.5, -1].map((k) => [radius * sind(k * half), radius * cosd(k * half)])]
const treads = Array.from({ length: steps }, (_, i) =>
  slab("tread", { outline, depth: 0.045, round: 0.008, mat: oak })
    .pin([0, rise * (i + 1) - 0.0225, 0], { by: [0, 0, 0], spin: turn * i }))

const posts = treads.map((tread, i) =>
  tube("post", { path: [polar(out, turn * i, rise * (i + 1)), polar(out, turn * i, rise * (i + 1) + rail)], radius: 0.009, mat: iron }))
tube("handrail", { path: posts.map((post) => post.tip), radius: 0.021, through: true, mat: look({ color: "#8a5532", rough: 0.4, coat: 0.3 }) })
