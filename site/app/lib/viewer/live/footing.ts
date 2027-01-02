import * as T from 'three'

const CELL = 0.5, TALL = 1.7, STEP = 0.45, WIDE = 0.24

export interface Gate { objects: T.Object3D[]; shut(): boolean }

export class Footing {
  private spots: number[] = []
  private cells = new Map<number, number[]>()
  private gate = new Map<number, Gate>()
  private tri = new T.Triangle()
  private near = new T.Vector3()

  constructor(root: T.Object3D, gates: Gate[]) {
    const v = [0, 1, 2].map(() => new T.Vector3()), one = new T.Matrix4()
    root.updateMatrixWorld(true)
    const doors = new Map(gates.flatMap(g => g.objects.map(o => [o, g] as const)))
    const add = (o: T.Mesh, at: T.Matrix4, gate?: Gate) => {
      const p = o.geometry.attributes.position!, index = o.geometry.index, many = index?.count ?? p.count
      for (let i = 0; i < many; i += 3) {
        v.forEach((q, k) => q.fromBufferAttribute(p, index ? index.getX(i + k) : i + k).applyMatrix4(at))
        const id = this.spots.length / 9, [x0, x1] = [Math.min(...v.map(q => q.x)), Math.max(...v.map(q => q.x))], [z0, z1] = [Math.min(...v.map(q => q.z)), Math.max(...v.map(q => q.z))]
        if (gate) this.gate.set(id, gate)
        this.spots.push(...v.flatMap(q => [q.x, q.y, q.z]))
        for (let a = this.cell(x0 - WIDE); a <= this.cell(x1 + WIDE); a++) for (let b = this.cell(z0 - WIDE); b <= this.cell(z1 + WIDE); b++) {
          const key = a * 65536 + b, had = this.cells.get(key)
          if (had) had.push(id)
          else this.cells.set(key, [id])
        }
      }
    }
    const visit = (o: T.Object3D, gate?: Gate) => {
      gate = doors.get(o) ?? gate
      if (o instanceof T.Mesh && !o.geometry.attributes._sway) {
        if (o instanceof T.InstancedMesh) for (let i = 0; i < Math.min(o.count, 400); i++) { o.getMatrixAt(i, one); add(o, one.premultiply(o.matrixWorld), gate) }
        else add(o, o.matrixWorld, gate)
      }
      for (const c of o.children) visit(c, gate)
    }
    visit(root)
  }

  private cell(x: number) {
    return Math.floor(x / CELL) + 32768
  }

  private *around(x: number, z: number) {
    const { spots: s, tri } = this
    for (const i of this.cells.get(this.cell(x) * 65536 + this.cell(z)) ?? []) {
      if (this.gate.get(i)?.shut() === false) continue
      tri.a.fromArray(s, i * 9)
      tri.b.fromArray(s, i * 9 + 3)
      tri.c.fromArray(s, i * 9 + 6)
      yield tri
    }
  }

  ground(x: number, z: number, eye: number) {
    let best = -Infinity
    for (const { a, b, c } of this.around(x, z)) {
      const d = (b.z - c.z) * (a.x - c.x) + (c.x - b.x) * (a.z - c.z), u = ((b.z - c.z) * (x - c.x) + (c.x - b.x) * (z - c.z)) / d, v = ((c.z - a.z) * (x - c.x) + (a.x - c.x) * (z - c.z)) / d
      if (!(u >= 0 && v >= 0 && u + v <= 1)) continue
      const y = a.y * u + b.y * v + c.y * (1 - u - v)
      if (y <= eye - TALL + STEP) best = Math.max(best, y)
    }
    return best
  }

  push(eye: T.Vector3) {
    for (const drop of [1.05, 0.5, 0.1]) {
      const y = eye.y - drop
      for (const t of this.around(eye.x, eye.z)) {
        t.closestPointToPoint(this.near.set(eye.x, y, eye.z), this.near)
        const dx = eye.x - this.near.x, dz = eye.z - this.near.z, far = Math.hypot(dx, dz)
        if (far >= WIDE || far < 1e-5 || Math.abs(this.near.y - y) > 0.25) continue
        eye.x += dx / far * (WIDE - far)
        eye.z += dz / far * (WIDE - far)
      }
    }
  }
}
