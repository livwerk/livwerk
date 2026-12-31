import { cosd, cyl, loft, look, params, scene, sind, torus, tube } from "livwerk"

const { hour, minute, height, finish } = params({
  hour: { value: 10, min: 0, max: 11, step: 1, note: "Hour hand" },
  minute: { value: 8, min: 0, max: 59, step: 1, note: "Minute hand" },
  height: { value: 0.52, min: 0.44, max: 0.68, unit: "m", note: "Overall height" },
  finish: { value: "lagoon", of: ["lagoon", "plum", "sand"], note: "Lacquer color" },
})
const tones = { lagoon: "#103c40", plum: "#542536", sand: "#c9a77a" }
const lacquer = look({ color: tones[finish], coat: 0.36, rough: 0.32 })
const gold = look({ color: "#dfa95c", metal: 0.8, rough: 0.29 })
const shell = look({ color: "#ffecca", rough: 0.32, coat: 0.2 })
const coral = look({ color: "#df5536", rough: 0.3, coat: 0.4 })

const r = 0.18, eye = height - r, bob = 0.1
const outline = scene.contour([
  ...Array.from({ length: 49 }, (_, i) => [r * cosd(i * 3.75), eye + r * sind(i * 3.75), 0]),
  [-r, 0.068, 0], [-0.112, 0, 0], [0.112, 0, 0], [r, 0.068, 0],
])
const flat = (line, z) => ({ at: [0, 0, z], section: line.points.map(([x, y]) => [-x, y]) })
loft("case", { sections: [flat(outline, -0.022), flat(outline, 0)], up: [0, 1, 0], curve: false, caps: true, mat: lacquer })
const inlay = (name, inset, wide, mat) => tube(name, { path: outline.offset(-inset, 0.0004).points, section: [[-wide, -0.001], [wide, -0.001], [wide, 0.001], [-wide, 0.001]], loop: true, up: outline.normal, mat })
inlay("band", 0.014, 0.003, gold)
inlay("thread", 0.022, 0.0009, shell)

const polar = (turn, out, z) => [-out * sind(turn * 360), eye + out * cosd(turn * 360), z]
const bar = (name, turn, from, to, z, radius, mat) =>
  tube(name, { path: [polar(turn, from, z), polar(turn, to, z)], radius, mat, float: true })
const disc = (name, y, z, radius, depth, mat) =>
  cyl(name, { radius, height: depth, round: depth * 0.2, mat, float: true }).lay("front").center([0, y, z + depth / 2])

for (let i = 0; i < 60; i++) {
  if (i % 5) bar("minute mark", i / 60, 0.13, 0.137, 0, 0.001, gold)
  else bar("hour mark", i / 60, 0.113, 0.137, 0, 0.003, shell)
}
bar("hour hand", (hour + minute / 60) / 12, -0.019, 0.089, 0.009, 0.005, gold)
bar("minute hand", minute / 60, -0.03, 0.123, 0.017, 0.003, shell)
disc("hub", eye, 0, 0.011, 0.022, gold)
disc("pin", eye, 0.022, 0.006, 0.003, coral)

tube("rod", { path: [[0, eye - 0.15, 0.004], [0, bob + 0.05, 0.004]], radius: 0.003, mat: gold, float: true })
disc("bob", bob, 0, 0.056, 0.01, shell)
disc("moon", bob + 0.006, 0.01, 0.034, 0.002, lacquer)
torus("bob ring", { radius: 0.056, tube: 0.0022, mat: gold }).lay("front").center([0, bob, 0.007])
