import { solid } from 'livwerk'
import { point } from './turning.js'

export const cast = (name, mesh, mat, crease = 38) => solid(name, {
  pos: mesh.pos.map(point), tris: mesh.tris.map(([a, b, c]) => [a, c, b]), mat, crease, float: true, through: true,
})
