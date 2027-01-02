import { BufferGeometry, Float32BufferAttribute, MathUtils } from 'three'
import { toCreasedNormals } from 'three/examples/jsm/utils/BufferGeometryUtils.js'
import { MIDDLE, wheel } from '../../../examples/orrery/gears.js'
import { blank, stud } from '../../../examples/orrery/turning.js'

interface Mesh { pos: number[][]; tris: number[][] }

function solid(mesh: Mesh, crease: number) {
  const flat = new BufferGeometry().setIndex(mesh.tris.flat())
  flat.setAttribute('position', new Float32BufferAttribute(mesh.pos.flatMap(([x, y, z]) => [x! / 1000, y! / 1000, z! / 1000]), 3))
  const made = toCreasedNormals(flat, MathUtils.degToRad(crease))
  return made.setAttribute('color', new Float32BufferAttribute(new Float32Array(made.attributes.position!.count * 3).fill(1), 3))
}

const made = new Map<number, Record<string, BufferGeometry>>()

export function cut(teeth: number) {
  let set = made.get(teeth)
  if (!set) {
    const { body, edging, jewel, bore, long } = wheel({ ...MIDDLE, teeth }, 0, [0, 0], -9), arbor = blank()
    stud(arbor, 0, 0, -34, bore, long, 24)
    made.set(teeth, set = { wheel: solid(body, 32), edging: solid(edging, 48), jewel: solid(jewel, 48), arbor: solid(arbor, 38) })
  }
  return set
}
