import { cosd, cyl, group, look, sind, tube } from "livwerk"
import { skin, turned } from "../lib/mesh.livwerk.js"
import { brass, brassTurned } from "../stock.livwerk.js"

export default (count) => {
  const lit = look({ name: "ringLight", color: "#fff1dc", rough: 0.6, glow: { color: "#ffd2a0", power: 4 } }), parts = []
  for (const [r, y, tilt, yaw] of [[0.95, 4.35, 7, 20], [0.66, 4.72, -9, 80], [0.42, 5.05, 8, 160]].slice(0, count)) {
    const ring = group("ring", [
      skin("band", turned([[r - 0.012, 0.004], [r + 0.012, 0.004], [r + 0.012, 0.05], [r - 0.012, 0.05], [r - 0.012, 0.004]], { segs: 160 }), brassTurned, 40),
      skin("glowInner", turned([[r - 0.0126, 0.045], [r - 0.0126, 0.005]], { segs: 160 }), lit, 40),
      skin("glowBelow", turned([[r - 0.0115, 0.0042], [r - 0.008, -0.0006], [r + 0.008, -0.0006], [r + 0.0115, 0.0042]], { segs: 160 }), lit, 40),
      ...[0, 120, 240].map((a) => tube("wire", { path: [[r * sind(a), 0.05, r * cosd(a)], [r * 0.12 * sind(a), 6.768 - y, r * 0.12 * cosd(a)]], radius: 0.0016, mat: brass })),
    ])
    parts.push(ring.pin([0, y, 0], { by: [0, 0, 0], lean: { front: tilt }, spin: yaw }))
  }
  parts.push(cyl("canopy", { radius: 0.17, height: 0.031, mat: brassTurned }).at([0, 6.72, 0]))
  return group("chandelier", parts)
}
