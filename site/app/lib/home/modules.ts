const sources = import.meta.glob<string>('../../../examples/orrery/*.js', { eager: true, query: '?raw', import: 'default' })
const shared = import.meta.glob<string>('../../../examples/orrery/packages/clock-hands/sun.js', { eager: true, query: '?raw', import: 'default' })

export const sun = Object.values(shared)[0]!
export const read = (file: string) => sources['../../../examples/orrery/' + file]!

export interface Module { id: string; file: string; line: string; lift: number; tag: [number, number, number] }

const layers: Record<string, { lift: number; tag: [number, number, number] }> = {
  hands: { lift: 0.5, tag: [0, 0.1, 0.015] },
  chapter: { lift: 0.365, tag: [0, 0.37, 0.005] },
  firmament: { lift: 0.245, tag: [0, 0.327, 0] },
  movement: { lift: 0.135, tag: [0, 0.125, -0.01] },
  case: { lift: 0, tag: [0, 0.385, -0.03] },
}

export const modules: Module[] = read('main.livwerk.js').split('\n').flatMap((line) => {
  const from = /^import .* from '(?:\.\/|@livwerk\/clock-)(\w+)(?:\.js)?'/.exec(line)?.[1]
  return from && layers[from] ? [{ id: from, line, file: /'(.*)'/.exec(line)![1]!, ...layers[from] }] : []
})

const owners = new Map(modules.filter(m => m.id !== 'hands').flatMap(m => [...read(m.id + '.js').matchAll(/cast\('([^']+)'/g)].map(([, part]) => [part!, m.id] as const)))

export function moduleOf(part: string) {
  const [group, piece] = part.split('.') as [string, string?]
  if (group !== 'Movement') return owners.get(group)
  return piece === 'Movement bed' ? 'case' : /^(Hour|Minute|Second)$/.test(piece ?? '') ? 'hands' : 'movement'
}
