import { Box3, Matrix4, Vector3 } from 'three'
import type { Project } from '../project'

export const maxBytes = 16 * 1024 * 1024
export const maxFaces = 120000
export const maxPoints = 240000
export const axes = [new Vector3(1, 0, 0), new Vector3(0, 1, 0), new Vector3(0, 0, 1)] as const
export const xyz = ['x', 'y', 'z'] as const
export const digits = (x: number) => Number(x.toPrecision(8))
export const tuple = (p: Vector3) => p.toArray().map(digits)
export const label = (s: unknown) => typeof s === 'string' ? s.slice(0, 50).replace(/[^a-zA-Z0-9_-]+/g, ' ').trim() : ''
export function check(ok: unknown, message = 'Invalid or incomplete mesh.'): asserts ok {
  if (!ok) throw new Error(message)
}
export const finish = { color: '#b5c2cf', rough: 0.6, metal: 0, alpha: 1 }
export interface MeshData {
  name: string
  mat: typeof finish
  pos: Vector3[]
  tris: number[]
  nrm?: Vector3[]
  rgb?: number[][]
  frame?: Matrix4
}
export function empty(name: string): MeshData {
  return { name, mat: { ...finish }, pos: [], tris: [] }
}
export interface Input { name: string; bytes: ArrayBuffer; scale: number; up: 'Y' | 'Z'; exact: boolean; link: boolean }
export interface Packed {
  mat: typeof finish
  pos: Float32Array
  tris: Uint32Array
  rgb?: Float32Array
  nrm?: Float32Array
}
export interface Result {
  project: Project
  warnings: string[]
  source: Packed[]
  parts: { title: string; shape: string; dimensions: string; pattern: string; controls: string[]; count: number }[]
  size: number[]
  triangles: number
  fitted: number
}

export class SceneData {
  warnings = new Set<string>()
  meshes: MeshData[] = []
  bounds = new Box3()
  triangles = 0
  points = 0
  constructor(public input: Input) {}
  budget(points: number, faces: number) {
    check(this.points + points <= maxPoints && this.triangles + faces <= maxFaces, 'Limit: 240k vertices and 120k triangles, including copies.')
  }
  add(m: MeshData) {
    this.budget(m.pos.length, m.tris.length / 3)
    this.points += m.pos.length
    this.triangles += m.tris.length / 3
    check(this.meshes.length < 512, 'Limit: 512 mesh groups.')
    check(m.tris.length % 3 === 0 && m.tris.every(i => Number.isInteger(i) && i >= 0 && i < m.pos.length))
    if (!m.tris.length) return
    const turn = this.input.up === 'Z' ? new Matrix4().makeRotationX(-Math.PI / 2) : null
    if (turn) {
      m.frame = turn.clone().multiply(m.frame ?? new Matrix4())
      m.nrm?.forEach(n => n.transformDirection(turn))
    }
    for (const p of m.pos) {
      if (turn) p.applyMatrix4(turn)
      p.multiplyScalar(this.input.scale)
      check(p.lengthSq() <= 1e12, 'Non-finite or huge coordinates. Check the unit.')
    }
    const good: number[] = [], ab = new Vector3(), ac = new Vector3()
    for (let i = 0; i < m.tris.length; i += 3) {
      const a = m.tris[i]!, b = m.tris[i + 1]!, c = m.tris[i + 2]!
      if (!ab.subVectors(m.pos[b]!, m.pos[a]!).cross(ac.subVectors(m.pos[c]!, m.pos[a]!)).lengthSq()) continue
      good.push(a, b, c)
      this.bounds.expandByPoint(m.pos[a]!).expandByPoint(m.pos[b]!).expandByPoint(m.pos[c]!)
    }
    if (good.length !== m.tris.length) this.warnings.add('Zero-area faces skipped.')
    m.tris = good
    if (m.nrm?.some(n => !(n.lengthSq() > 0.99 && n.lengthSq() < 1.01))) delete m.nrm
    if (good.length) this.meshes.push(m)
  }
}

export function pack(m: MeshData): Packed {
  const vectors = (rows: Vector3[]) => {
    const data = new Float32Array(rows.length * 3)
    rows.forEach((p, i) => p.toArray(data, 3 * i))
    return data
  }
  return { mat: m.mat, pos: vectors(m.pos), tris: new Uint32Array(m.tris), nrm: m.nrm && vectors(m.nrm), rgb: m.rgb && new Float32Array(m.rgb.flat()) }
}
