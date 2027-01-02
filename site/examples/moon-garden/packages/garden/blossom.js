import { livwerk, rand } from "livwerk"

const { sin, cos, PI } = Math
const TONES = { light: [0.93, 0.74, 0.78], deep: [0.86, 0.44, 0.53], heart: [0.62, 0.13, 0.22], wood: [0.13, 0.075, 0.06] }

export const petal = (long, put, place, tone) => {
  const rows = [[0, 0.05], [0.3, 0.34], [0.62, 0.42], [0.86, 0.3], [1, 0.12]].map(([t, w]) => [-1, 0, 1].map((s) => put(place(s * w * long, t * long - (t === 1 && s === 0 ? 0.09 * long : 0), 0.14 * long * (s * s + t * t)), tone(t))))
  return rows.slice(1).flatMap((b, i) => { const a = rows[i]; return [0, 1].flatMap((k) => [a[k], a[k + 1], b[k + 1], a[k], b[k + 1], b[k]]) })
}

const sprig = (seed) => {
  let n = seed * 131
  const roll = () => rand(n++), m = { pos: [], uv: [], color: [], tris: [] }
  const put = (p, c) => { m.pos.push(p); m.uv.push([0, 0]); m.color.push([...c.map((x) => Math.round(255 * x)), 255]); return m.pos.length - 1 }
  const stick = (a, b, r) => { const d = [b[0] - a[0], b[1] - a[1]], l = Math.hypot(...d), u = [(-d[1] / l) * r, (d[0] / l) * r], q = [a, b].flatMap((p) => [-1, 1].map((s) => put([p[0] + s * u[0], p[1] + s * u[1], p[2] ?? 0], TONES.wood))); m.tris.push(q[0], q[1], q[3], q[0], q[3], q[2]) }
  stick([0, 0, 0], [0.01, 0.16, 0], 0.0026)
  stick([0.01, 0.16, 0], [-0.005, 0.3, 0], 0.0018)
  for (let i = 0; i < 26; i++) {
    const y = 0.05 + 0.25 * (i / 25), a = 2 * PI * roll(), far = 0.03 + 0.065 * roll(), at = [cos(a) * far, y + sin(a) * far * 0.8, 0.012 * i * roll()], open = 0.017 + 0.006 * roll(), turn = 2 * PI * roll(), squash = 0.55 + 0.45 * roll(), pale = roll()
    stick([0.004, y - 0.01, 0], at, 0.0007)
    const tone = (t) => TONES.light.map((x, k) => (x + (TONES.deep[k] - x) * (0.3 * pale + 0.55 * (1 - t) ** 2)))
    for (let k = 0; k < 5; k++) { const w = turn + (k * 2 * PI) / 5; m.tris.push(...petal(open, put, (x, v, z) => [at[0] + cos(w) * x + sin(w) * v, at[1] + (-sin(w) * x + cos(w) * v) * squash, at[2] + z], tone)) }
    const c = Array.from({ length: 6 }, (_, k) => put([at[0] + 0.0026 * cos(k * 1.047), at[1] + 0.0026 * sin(k * 1.047), at[2] + 0.004], TONES.heart))
    m.tris.push(c[0], c[1], c[2], c[0], c[2], c[3], c[0], c[3], c[4], c[0], c[4], c[5])
  }
  return m
}

let card
export const blossoms = () => {
  if (card && livwerk.stage.list({}).materials?.includes("blossom")) return card
  livwerk.mat.set({ name: "blossom-base", color: "#ffffff", two_sided: true, set: { "surf.rough": 0.7 } })
  const ids = [1, 2, 3, 4].map((k) => { const id = "blossom-model" + k, m = sprig(k); livwerk.mesh.raw({ id, ...m, mat: "blossom-base", crease: 180 }); return id })
  card = livwerk.bake.card({ into: "blossom", size: [256, 320], cols: 4, maps: 512, margin: 3, cut: 0.4, cells: ids.map((id) => ({ ids: [id], from: "front" })) }).cells
  livwerk.mesh.delete({ ids })
  livwerk.mat.set({ name: "blossom", two_sided: true, set: { "surf.rough": 0.7, "surf.trans": 0.9, "surf.trans_color": "#f2b8c2" } })
  return card
}
