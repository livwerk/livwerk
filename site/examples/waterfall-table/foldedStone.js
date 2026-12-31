import { group, plate, stone } from "livwerk"

export function foldedStone({
  name = 'slab', width = 1.08, height = 0.38, depth = 0.52,
  thickness = 0.032, stock = stone(), polish = 0.72, mm = 0.6
} = {}) {
  if (![width, height, depth, thickness, mm].every(n => Number.isFinite(n) && n > 0))
    throw new Error('Dimensions, thickness and sample spacing must be positive')
  if (thickness >= Math.min(width / 2, height, depth) || width < Math.min(height, depth))
    throw new Error('Check the slab thickness and top proportions')
  if (!['stone', 'porous', 'rock'].includes(stock?.kind))
    throw new Error('Use uncut stone, porous or rock stock')
  if (!Number.isFinite(polish) || polish < 0 || polish > 1)
    throw new Error('Polish must be between 0 and 1')

  const a = width / 2, b = a - thickness, low = height - thickness
  const edge = { depth, round: Math.min(0.0008, thickness / 12) }
  const crown = plate(name + ' top', { outline: [
    [-b, low], [b, low], [a, height], [-a, height]
  ], ...edge }).center([0, height - thickness / 2, 0])
  const falls = [-1, 1].map(sign => {
    const line = [[b, 0], [a, 0], [a, height], [b, low]]
    const profile = sign > 0 ? line : line.reverse().map(([x, y]) => [-x, y])
    return plate(name + (sign > 0 ? ' right' : ' left'), { outline: profile, ...edge })
      .center([sign * (a - thickness / 2), height / 2, 0])
  })
  const sheet = stock.cut({ w: width, d: depth, fold: true, fullBack: true, mm }).polish(polish)
  return group(name, [crown, ...falls]).look(sheet)
}
