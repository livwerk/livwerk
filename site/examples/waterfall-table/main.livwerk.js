import { box, group, look, params, porous, stone } from "livwerk"
import { foldedStone } from './foldedStone.js'

const { width, height, depth, thickness, style, seed, polish } = params({
  width: { value: 1.08, min: 0.72, max: 1.45, unit: 'm' },
  height: { value: 0.38, min: 0.3, max: 0.52, unit: 'm' },
  depth: { value: 0.52, min: 0.36, max: 0.72, unit: 'm' },
  thickness: { value: 0.032, min: 0.022, max: 0.048, unit: 'm' },
  style: { value: 'jade', of: ['jade', 'frost', 'sand'] },
  seed: { value: 37, min: 1, max: 999 },
  polish: { value: 0.72, min: 0, max: 1 }
})

const quarry = {
  jade: () => stone({ seed, color: '#24423e', dark: '#122c30', dye: '#d2d9bf',
    rust: '#bf9160', flow: 71, fan: 14, vein: 9, gap: 185, thread: 0.9, strands: 4 }),
  frost: () => stone({ seed, color: '#eee9df', dark: '#c1c5c6', dye: '#736c68',
    rust: '#b37633', flow: 54, fan: 28, vein: 16, gap: 264, contrast: 0.38 }),
  sand: () => porous({ seed, color: '#d6ba94', band: 12, wave: 8, flow: 9,
    holes: 0.38, pore: 7, contrast: 0.43 })
}
const shell = foldedStone({ width, height, depth, thickness, stock: quarry[style](), polish })
const brass = look({ color: '#bc905d', metal: 0.89, rough: 0.34 })
const lacquer = look({ color: '#552723', coat: 0.28, rough: 0.36 })
const span = width - 2 * thickness
const shelfDepth = depth * 0.64
const level = height * 0.32
const rails = [-1, 1].map(side =>
  box(side > 0 ? 'front rail' : 'back rail', { size: [span, 0.018, 0.024], mat: brass, round: 0.002 })
    .center([0, level - 0.009, side * shelfDepth * 0.36]))
const tray = box('tray', { size: [span - 0.052, 0.016, shelfDepth], mat: lacquer, round: 0.006 })
  .center([0, level + 0.008, 0])
const lip = box('lip', { size: [span - 0.088, 0.026, 0.008], mat: brass, round: 0.003 })
  .center([0, level + 0.029, 0.012 - shelfDepth / 2])

group('waterfall table', [shell, ...rails, tray, lip])
