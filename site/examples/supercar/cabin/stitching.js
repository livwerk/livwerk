import { solid } from "livwerk"
import { mesh, rope } from "@livwerk/bodywork/shape/strand"

export const welt = (name, line, { r = 0.0036, lod = 0, mat }) => {
  const m = mesh()
  rope(m, line, r, [6, 4, 3][lod], { shut: true })
  return solid(name, { ...m, crease: 85, mat, float: true, through: true })
}

export const stitches = (name, at, length, { long = 0.0065, gap = 0.0035, r = 0.0009, lod = 0, mat }) => {
  const m = mesh()
  if (lod)
    rope(
      m,
      Array.from({ length: 90 }, (_, i) => at((length * i) / 89)),
      r * 1.2,
      3,
    )
  else
    for (let s = gap; s + long < length; s += long + gap) {
      const a = at(s, -0.0004)
      const b = at(s + long / 2, r * 0.9)
      const c = at(s + long, -0.0004)

      rope(m, [a, b, c], r, 4, { caps: false })
    }
  return solid(name, { ...m, crease: 85, mat, float: true, through: true })
}
