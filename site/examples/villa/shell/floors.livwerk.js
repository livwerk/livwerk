import { cyl, faces, group, look, solid, torus } from "livwerk"
import { attic, ceiling, rooms, storey, well } from "../plan.livwerk.js"
import { dice } from "../lib/mesh.livwerk.js"
import { boards, planks, slats, span } from "../lib/parts.livwerk.js"
import { bronze, ceilingCoat, oak, paint, plankLook, travertine, walnut } from "../stock.livwerk.js"

export const paving = (name, stock, { x0, x1, z0, z1, y, size = 1.2, gap = 0.003, thick = 0.02, polish = 0.8, kinds = 8, seed = 1, mm = 1, skip }) => {
  const r = dice(seed), nx = Math.round((x1 - x0) / size), nz = Math.round((z1 - z0) / size), dx = (x1 - x0) / nx, dz = (z1 - z0) / nz, soft = 0.0014
  const sheet = faces(Array.from({ length: kinds }, (_, k) => stock.with({ seed: seed * 10 + k }).cut({ w: size, h: size }).fill(0.85).polish(polish)), { width: size * 4, mm }), pos = [], uv = [], tris = []
  for (let i = 0; i < nx; i++) for (let j = 0; j < nz; j++) {
    const x = x0 + (i + 0.5) * dx, z = z0 + (j + 0.5) * dz, turn = Math.floor(4 * r()), [u0, v0] = sheet.at[Math.floor(kinds * r())], hx = (dx - gap) / 2, hz = (dz - gap) / 2, dip = 0.0004 * r()
    if (skip?.(x, z)) continue
    const put = (sx, sz, inset, low) => {
      const a = sx * (hx - inset), b = sz * (hz - inset), [p, q] = [[a, b], [-b, a], [-a, -b], [b, -a]][turn]
      uv.push([u0 + size / 2 + p * 0.985, v0 + size / 2 + q * 0.985].map((t) => t + 0.7 * low))
      return pos.push([x + a, y - dip - low, z + b]) - 1
    }
    const rings = [[0, thick], [0, soft], [soft, 0]].map(([inset, low]) => [[-1, 1], [1, 1], [1, -1], [-1, -1]].map(([sx, sz]) => put(sx, sz, inset, low)))
    for (let k = 0; k < 2; k++) for (let e = 0; e < 4; e++) { const f = (e + 1) % 4; tris.push(rings[k][e], rings[k][f], rings[k + 1][f], rings[k][e], rings[k + 1][f], rings[k + 1][e]) }
    const [a, b, c, d] = rings[2]
    tris.push(a, b, c, a, c, d)
  }
  return solid(name, { pos, uv, tris }, { crease: 20, mat: { mat: sheet.mat } })
}

export const downstairs = () => {
  span("screed", [-5, -0.2, -8], [13, -0.031, 8], paint.shadow, 0)
  paving("floor", travertine, { x0: -5, x1: 13, z0: -8, z1: 8, y: 0, polish: 0.86, seed: 5 })
  span("oakBase", [-12, -0.2, -8], [-5, -0.02, 8], paint.shadow, 0)
  planks("oakFloor", plankLook.oak, { x0: -12, x1: -5, z0: -8, z1: 8, y0: -0.018, y1: 0, wide: 0.19, gap: 0.0015, long: 2.2, dir: "x", seed: 14 })
}

export const upstairs = () => {
  const coat = ceilingCoat.cut({ tile: [4.8, 4.8] })
  const slab = (name, x0, x1, z0, z1) => { span(name, [x0, ceiling, z0], [x1, storey - 0.02, z1], undefined, 0).material = coat }
  slab("slabWest", -12, -5, -8, 8)
  slab("slabEast", 6, 13, -8, 8)
  slab("slabHallA", -4.91, well.x0, -8, -1)
  slab("slabHallB", well.x0, well.x1, -8, well.z0)
  slab("slabHallC", well.x1, 5.91, -8, -1)
  const floor = (name, r, seed) => planks(name, plankLook.oak, { x0: r.x0, x1: r.x1, z0: r.z0, z1: r.z1, y0: storey - 0.018, y1: storey, wide: 0.19, gap: 0.0015, long: 2.2, seed })
  planks("galleryFloorA", plankLook.oak, { x0: -4.9, x1: well.x0, z0: -8, z1: -1, y0: storey - 0.018, y1: storey, wide: 0.19, gap: 0.0015, long: 2.2, seed: 21 })
  planks("galleryFloorB", plankLook.oak, { x0: well.x1, x1: 5.9, z0: -8, z1: -1, y0: storey - 0.018, y1: storey, wide: 0.19, gap: 0.0015, long: 1.4, seed: 22 })
  floor("bedroomFloor", rooms.bedroom, 23)
  floor("studioFloor", rooms.studio, 24)
  const edge = group("galleryEdge", [
    span("nose", [-4.91, ceiling - 0.02, -1.1], [5.91, storey + 0.02, -0.93]),
    span("wellWest", [well.x0 - 0.03, ceiling - 0.01, well.z0], [well.x0 + 0.005, storey + 0.01, well.z1 - 0.11]),
    span("wellEast", [well.x1 - 0.005, ceiling - 0.01, well.z0], [well.x1 + 0.03, storey + 0.01, well.z1 - 0.11]),
    span("wellNorth", [well.x0, ceiling - 0.01, well.z0 - 0.03], [well.x1, storey + 0.01, well.z0 + 0.005]),
  ])
  edge.material = walnut.cut().polish(0.2)
}

export const topCeiling = () => {
  const lid = (name, r) => { span(name, [r.x0, attic, r.z0], [r.x1, attic + 0.2, r.z1], undefined, 0).material = ceilingCoat.cut({ tile: [4.8, 4.8] }) }
  for (const k of ["living", "gallery", "bedroom", "studio"]) lid(k + "Lid", rooms[k])
}

export const livingCeiling = () => {
  const [a, b, c, d, top] = [-4.25, 5.25, 0.55, 6.45, attic], coat = ceilingCoat.cut({ tile: [4.8, 4.8] }), white = (name, p, q) => { span(name, p, q, undefined, 0.002).material = coat }
  span("boardBack", [a, top - 0.034, c], [b, top - 0.03, d], paint.shadow, 0)
  boards("ceilingBoards", oak, { x0: a, x1: b, z0: c, z1: d, y0: top - 0.05, y1: top - 0.034, wide: 0.112, gap: 0.008, long: 3.1, seed: 31, side: -1, polish: 0.12 })
  white("trimNorth", [a - 0.09, top - 0.056, c - 0.09], [b + 0.09, top, c - 0.012])
  white("trimSouth", [a - 0.09, top - 0.056, d + 0.012], [b + 0.09, top, d + 0.09])
  white("trimWest", [a - 0.09, top - 0.056, c - 0.012], [a - 0.012, top, d + 0.012])
  white("trimEast", [b + 0.012, top - 0.056, c - 0.012], [b + 0.09, top, d + 0.012])
  white("curtainPelmet", [-4.9, top - 0.14, 7.34], [5.9, top, 7.38])
  span("curtainRail", [-4.7, top - 0.026, 7.663], [5.7, top - 0.001, 7.697], paint.white)
}

export const downlights = () => {
  const trim = look({ name: "downlightTrim", color: "#e9e4da", rough: 0.5 }), lens = look({ name: "downlightLens", color: "#fff3e2", glow: { color: "#ffd9b0", power: 9 } })
  const spot = (x, y, z) => { torus("downlight", { radius: 0.05, tube: 0.006, mat: trim }).center([x, y, z]); cyl("lens", { radius: 0.045, height: 0.004, mat: lens }).at([x, y - 0.004, z]) }
  for (const x of [-4, -2, 0, 2, 5.2]) for (const z of [-2, -4.4, -6.8]) spot(x, ceiling - 0.001, z)
  for (const x of [-4.2, -1.6, 1, 3.6, 5.5]) spot(x, attic - 0.001, 0.05)
}

export const livingPanelling = () => {
  const x = 5.91, y0 = ceiling + 0.02, y1 = storey + 0.6
  slats("panelStrips", walnut, { axis: "z", at: x, face: -1, a: -0.86, b: 7.66, y0: y0 + 0.012, y1, pitch: 0.152, wide: 0.146, deep: 0.018, back: paint.shadow })
  for (const y of [y0, y1]) span("panelTrim", [x - 0.03, y - 0.006, -0.88], [x + 0.005, y + 0.008, 7.74], bronze.cut().brush(0.2).polish(0.34))
  const veneer = solid("westVeneer", { pos: [[-4.895, storey + 0.012, -1], [-4.895, storey + 0.012, 7.5], [-4.895, attic - 0.1, 7.5], [-4.895, attic - 0.1, -1]], tris: [0, 2, 1, 0, 3, 2] })
  veneer.material = walnut.cut({ w: 8.5, h: 3.1, grain: "h", leaf: 0.3, match: "book", turn: 0 }).polish(0.2)
}
