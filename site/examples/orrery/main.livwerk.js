import { look, params, render } from 'livwerk'
import { hands } from '@livwerk/clock-hands'
import { chapter } from './chapter.js'
import { firmament } from './firmament.js'
import { movement } from './movement.js'
import { train } from './train.js'
import { casework, meridian, plinth } from './case.js'

const { finish, hour, minute, speed, phase } = params({
  finish: { value: 'midnight', of: ['midnight', 'ivory', 'verdigris'], note: 'Enamel and metalwork' },
  hour: { value: 10, min: 0, max: 11, step: 1, note: 'Hours' },
  minute: { value: 9, min: 0, max: 59, step: 1, note: 'Minutes' },
  speed: { value: 1, min: 1, max: 12, step: 1, note: 'Clock speed (×)' },
  phase: { value: 0.34, min: 0.03, max: 0.97, step: 0.01, note: 'Illuminated fraction' },
})
const colors = {
  midnight: ['#091426', '#061738', '#091e4c', '#e6ae60', '#ffe5a0', '#a86930', '#fbe8bb'],
  ivory: ['#653625', '#fff2d5', '#1e3955', '#cb8649', '#ffd68a', '#9d4a2a', '#392825'],
  verdigris: ['#073635', '#0a5247', '#0d4b4e', '#f3a675', '#ffcd92', '#b55e38', '#fff1c9'],
}
const [body, dial, sky, brass, gold, copper, ink] = colors[finish]
const metal = (color, rough = 0.23) => look({ color, metal: 1, rough })
const enamel = (color, metal = 0.22) => look({ color, metal, rough: 0.22, coat: 0.19, coat_rough: 0.14 })
const p = {
  case: enamel(body, 0.45), reed: metal(body, 0.29), dial: enamel(dial, 0.65), sky: enamel(sky, 0.55),
  deep: metal('#19202c', 0.41), brass: metal(brass, 0.27), copper: metal(copper, 0.32),
  polish: metal(gold, 0.15), light: look({ color: '#ffe8ac', metal: 0.6, rough: 0.29 }),
  ink: look({ color: ink, metal: 0.36, rough: 0.29 }), pearl: enamel('#fff2d5'),
  vermilion: enamel(finish === 'ivory' ? '#b12019' : '#ff5035', 0.1),
  amber: look({ color: '#f08a24', metal: 0.3, rough: 0.2, coat: 0.5 }),
  ruby: look({ color: '#840925', metal: 0.46, rough: 0.13, coat: 0.56 }),
}
const bed = casework(p)
meridian(p)
plinth(p)
chapter(p)
const wheels = movement(p, minute)
firmament(p, phase)
const looks = { gold: p.polish, amber: p.amber, pearl: p.pearl, ruby: p.ruby, red: p.vermilion }
train(bed, wheels, hands(looks, { hour, minute, second: 37, at: [0, 0.224, 0.01] }), speed)

render('studio', {
  name: finish, size: [1760, 1600], spp: 36,
  from: { left: -21, up: 8 }, frame: 0.836, side: { up: 0.071 }, lens: 90,
  key: { left: 68, up: 38 }, back: '#efebe5', exposure: -0.08,
})
