import { Color, ShapeUtils, Vector2, Vector3 } from 'three'
import { check, empty, label, maxFaces, maxPoints, type SceneData } from './mesh'

function* lines(buffer: ArrayBuffer) {
  const s = new TextDecoder().decode(buffer)
  for (let i = 0; i < s.length;) {
    let j = s.indexOf('\n', i)
    if (j < 0) j = s.length
    check(j - i <= 65536, 'Excessive line length.')
    const line = s.slice(i, j).split('#', 1)[0]!.trim()
    if (line) yield line.split(/\s+/)
    i = j + 1
  }
}
function point(row: string[]) {
  const p = new Vector3(Number(row[1]), Number(row[2]), Number(row[3]))
  check(Number.isFinite(p.lengthSq()))
  return p
}
function index(token: string, n: number) {
  const i = Number(token), k = i < 0 ? n + i : i - 1
  check(Number.isInteger(k) && k >= 0 && k < n, 'Bad OBJ face index.')
  return k
}
function triangles(face: Vector3[]) {
  if (face.length === 3) return [[0, 1, 2]]
  const normal = new Vector3(), temp = new Vector3()
  face.forEach((p, i) => normal.add(temp.crossVectors(p, face[(i + 1) % face.length]!)))
  const front = normal.normalize()
  const right = new Vector3().crossVectors(front, Math.abs(front.y) < 0.9 ? new Vector3(0, 1, 0) : new Vector3(1, 0, 0)).normalize()
  const up = new Vector3().crossVectors(front, right)
  const loop = face.map(p => new Vector2(p.dot(right), p.dot(up)))
  const tris = ShapeUtils.triangulateShape(loop, [])
  check(tris.length, 'Cannot triangulate an OBJ polygon. Export triangles instead.')
  return tris
}

export function obj(scene: SceneData) {
  const verts: Vector3[] = [], normals: Vector3[] = [], colors: (number[] | null)[] = []
  const keys = new Map<string, number>()
  let m = empty(''), anyColor = false, allNormals = true
  const flush = (name: string) => {
    if (anyColor) m.mat.color = '#ffffff'
    else delete m.rgb
    if (!allNormals) delete m.nrm
    if (m.tris.length) scene.add(m)
    m = empty(name)
    anyColor = false
    allNormals = true
    keys.clear()
  }
  for (const row of lines(scene.input.bytes)) {
    switch (row[0]) {
      case 'v': {
        check(verts.length < maxPoints, 'Limit: 240k vertices.')
        verts.push(point(row))
        if (row.length === 7 || row.length === 8) {
          const rgb = row.slice(4, 7).map(Number)
          check(rgb.every(c => c >= 0 && c <= 1))
          colors.push(new Color().fromArray(rgb).convertSRGBToLinear().toArray())
        } else colors.push(null)
        break
      }
      case 'vn':
        check(normals.length < maxPoints)
        normals.push(point(row).normalize())
        break
      case 'o': case 'g': flush(label(row.slice(1).join(' '))); break
      case 'mtllib': case 'usemtl':
        scene.warnings.add('External materials ignored. OBJ vertex colors supported.')
        if (row[0] === 'usemtl') flush(m.name)
        break
      case 'f': {
        check(row.length >= 4 && row.length <= 1025, 'Expect 3–1024 corners per face.')
        const ids = row.slice(1).map(token => {
          const [v, , n] = token.split('/')
          const i = index(v!, verts.length), j = n ? index(n, normals.length) : -1
          const key = i + ':' + j, old = keys.get(key)
          if (old !== undefined) return old
          if (colors[i]) anyColor = true
          if (j < 0) allNormals = false
          const id = m.pos.length
          m.pos.push(verts[i]!.clone())
          ;(m.rgb ??= []).push(colors[i] ?? [1, 1, 1])
          if (j >= 0) (m.nrm ??= []).push(normals[j]!.clone())
          keys.set(key, id)
          return id
        })
        for (const tri of triangles(ids.map(i => m.pos[i]!))) for (const i of tri) m.tris.push(ids[i]!)
        scene.budget(m.pos.length, m.tris.length / 3)
      }
    }
  }
  flush('')
}

export function stl(scene: SceneData) {
  const data = new DataView(scene.input.bytes)
  const count = data.byteLength >= 84 ? data.getUint32(80, true) : 0
  let m = empty('')
  const keys = new Map<string, number>()
  function add(p: Vector3) {
    const key = p.toArray().join(',')
    let i = keys.get(key)
    if (i === undefined) {
      i = m.pos.length
      keys.set(key, i)
      m.pos.push(p)
    }
    m.tris.push(i)
    scene.budget(m.pos.length, m.tris.length / 3)
  }
  if (84 + 50 * count === data.byteLength) {
    check(count <= maxFaces, 'Limit: 120k triangles.')
    const read = (i: number) => data.getFloat32(i, true)
    for (let i = 96; i < data.byteLength; i += 50) {
      for (let k = i; k < i + 36; k += 12) add(new Vector3(read(k), read(k + 4), read(k + 8)))
    }
  } else {
    for (const row of lines(scene.input.bytes)) {
      if (row[0]?.toLowerCase() === 'solid') {
        if (m.tris.length) scene.add(m)
        m = empty(label(row[1]))
        keys.clear()
      }
      if (row[0]?.toLowerCase() === 'vertex') add(point(row))
    }
  }
  scene.add(m)
}
