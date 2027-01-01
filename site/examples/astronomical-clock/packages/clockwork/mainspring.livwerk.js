import { cosd, cyl, group, mm, sind, torus, tube } from "livwerk"

export const part = {
  name: "Mainspring",
  provide: "mechanism.mainspring",
  note: "An open barrel with a coiled blue steel spring",
  params: {
    radius: { value: 0.036, min: 0.01, max: 0.2, unit: "m", note: "Inside of the barrel" },
    height: { value: 0.012, min: 0.003, max: 0.1, unit: "m" },
    wound: { value: 0.75, min: 0, max: 1, note: "0 lies against the wall, 1 is tight around the arbor" },
    brass: { value: { color: "#c99343", metal: 1, rough: 0.3 }, role: "wheel" },
    steel: { value: { color: "#2b4a86", metal: 1, rough: 0.22 }, role: "blued" },
  },
  physics: { density: 7850 },
}

export default ({ radius, height, wound, brass, steel }) => {
  const core = radius * 0.17, strip = radius * 0.016, room = radius - core, turns = 7 + wound * 4
  const floor = cyl("floor", { radius: radius + mm(1.6), height: mm(1.2), round: mm(0.3), mat: brass }).lay("front").center([0, 0, mm(0.6)])
  const wall = torus("wall", { radius: radius + mm(0.9), tube: mm(0.9), mat: brass }).lay("front").center([0, 0, height])
  const ring = cyl("drum", { radius: radius + mm(1.8), height, mat: brass }).lay("front").center([0, 0, height / 2])
    .subtract(cyl("inside", { radius, height: height * 3 }).lay("front").center([0, 0, height / 2]))
  const arbor = cyl("arbor", { radius: core, height: height + mm(3), round: mm(0.6), mat: brass }).lay("front").center([0, 0, height / 2 + mm(1.5)])
  const steps = Math.round(turns * 30), pack = (u) => (wound > 0.5 ? u ** (0.7 + wound * 0.5) : 1 - (1 - u) ** (1.9 - wound))
  const path = Array.from({ length: steps + 1 }, (_, i) => {
    const u = i / steps, at = core + strip + (room - strip * 2) * pack(u), a = u * turns * 360
    return [-at * sind(a), at * cosd(a), height * 0.52]
  })
  const coil = tube("spring", { path, section: [[-strip, -height * 0.36], [strip, -height * 0.36], [strip, height * 0.36], [-strip, height * 0.36]], up: [0, 0, 1], mat: steel, curve: false, float: true })
  const square = cyl("winding square", { radius: core * 0.62, height: mm(6), segs: 4, mat: steel }).lay("front").center([0, 0, height + mm(5)])
  return group("mainspring", [floor, ring, wall, arbor, coil, square], { spots: { axis: arbor.axis, seat: [0, 0, 0] } })
}
