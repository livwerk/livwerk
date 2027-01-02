import { group, solid, tube } from "livwerk"
import { stair, storey } from "../plan.livwerk.js"
import { span } from "../lib/parts.livwerk.js"
import { brass, paint, walnut } from "../stock.livwerk.js"

export default () => {
  const { x0, x1, z0, z1, steps } = stair, rise = storey / steps, run = (z1 - z0) / steps, mid = (x0 + x1) / 2
  const treads = group("treads", Array.from({ length: steps - 1 }, (_, i) => { const y = rise * (i + 1), z = z0 + run * (i + 0.5), d = Math.abs(run) / 2 + 0.02; return span("tread", [x0, y - 0.07, z - d], [x1, y, z + d], undefined, 0.006) }))
  treads.material = walnut.cut().polish(0.34)
  for (const x of [mid - 0.32, mid + 0.32]) tube("stringer", { path: [[x, 0, z0 + 0.12], [x, 0.1, z0 - 0.02], [x, storey - 0.22, z1 - run * 0.4]], radius: 0.05, curve: false, mat: paint.steelBlack })
  for (const x of [x0 + 0.015, x1 - 0.015]) {
    const a = [x, 0.02, z0 + 0.1], b = [x, storey - 0.12, z1 + 0.05], h = 0.95
    solid("stairGlass", { pos: [a, b, [x, b[1] + h, b[2]], [x, a[1] + h, a[2]]], tris: [0, 1, 2, 0, 2, 3] }, { mat: paint.railGlass })
    tube("stairRail", { path: [[x, a[1] + h, a[2]], [x, b[1] + h, b[2]]], radius: 0.018, mat: brass })
  }
}

export const galleryRail = () => {
  const y = storey, parts = [], rail = (a, b) => {
    const lo = a.map((v, i) => Math.min(v, b[i])), hi = a.map((v, i) => Math.max(v, b[i])), pad = (d) => [[lo[0] - (lo[0] === hi[0] ? d : 0), 0, lo[1] - (lo[1] === hi[1] ? d : 0)], [hi[0] + (lo[0] === hi[0] ? d : 0), 0, hi[1] + (lo[1] === hi[1] ? d : 0)]], bar = (name, d, y0, y1, mat, round) => { const [p, q] = pad(d); return span(name, [p[0], y0, p[2]], [q[0], y1, q[2]], mat, round) }
    const long = Math.hypot(hi[0] - lo[0], hi[1] - lo[1]), n = Math.max(1, Math.round(long / 1.4)), flat = lo[1] === hi[1]
    for (let i = 0; i < n; i++) { const t = (k) => (flat ? [lo[0] + (long * k) / n, lo[1]] : [lo[0], lo[1] + (long * k) / n]), p = t(i + 0.006), q = t(i + 0.994); parts.push(span("railPane", flat ? [p[0], y + 0.04, p[1] - 0.001] : [p[0] - 0.001, y + 0.04, p[1]], flat ? [q[0], y + 1, q[1] + 0.001] : [q[0] + 0.001, y + 1, q[1]], paint.railGlass, 0)) }
    const end = long < 2 ? "End" : ""
    parts.push(bar("railTop" + end, 0.02, y + 1, y + 1.035, brass, 0.01), bar("railShoe" + end, 0.018, y, y + 0.05, brass, 0.003))
  }
  rail([-4.88, -1], [2.9, -1])
  rail([4.5, -1], [5.88, -1])
  rail([2.9, -7.1], [2.9, -1])
  rail([4.5, -7.1], [4.5, -1])
  return group("galleryRail", parts)
}
