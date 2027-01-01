export const axes = ['x', 'y', 'z'] as const
export type Axis = typeof axes[number]
export const metrics = ['size', 'ratio', 'gap', 'align', 'mate', 'fit', 'triangles', 'parts'] as const
export type Metric = typeof metrics[number]
export interface Rule {
  metric: Metric
  part?: string
  other?: string
  axis?: Axis
  over?: Axis
  min?: number
  max?: number
}
export interface Policy {
  only?: string[]
  freeze?: string[]
  rules?: Rule[]
  quality?: 'new' | 'all' | 'report'
}

export const usesAxis = (m: Metric) => ['size', 'ratio', 'align', 'mate'].includes(m)
export const paired = (m: Metric) => ['gap', 'align', 'mate', 'fit'].includes(m)

function fields(value: unknown, allowed: string[], at: string): asserts value is Record<string, unknown> {
  if (!value || typeof value !== 'object' || Array.isArray(value)) throw Error(at + ': expected an object.')
  for (const k of Object.keys(value)) if (!allowed.includes(k)) throw Error(at + ': unknown field “' + k + '”.')
}

function selector(id: unknown, at: string): asserts id is string {
  if (typeof id !== 'string' || !id.trim()) throw Error(at + ': expected a nonempty part ID.')
}

function rule(input: unknown, index: number): Rule {
  const at = 'Rule ' + (index + 1)
  fields(input, ['metric', 'part', 'other', 'axis', 'over', 'min', 'max'], at)
  const m = input.metric as Metric
  if (!metrics.includes(m)) throw Error(at + ': unknown metric.')
  if (input.part !== undefined) selector(input.part, at)
  if (paired(m) || (m === 'ratio' && input.other !== undefined)) selector(input.other, at)
  else if (input.other !== undefined) throw Error(at + ': unexpected other part.')
  if (paired(m) && (!input.part || input.part === input.other)) throw Error(at + ': select two different parts.')
  for (const key of ['axis', 'over'] as const) {
    if (key === 'over' ? m === 'ratio' : usesAxis(m)) {
      if (!axes.includes(input[key] as Axis)) throw Error(at + ': choose x, y or z for ' + key + '.')
    } else if (input[key] !== undefined) throw Error(at + ': unexpected ' + key + '.')
  }
  const { min, max } = input
  if (min === undefined && max === undefined) throw Error(at + ': set a minimum or maximum.')
  for (const n of [min, max]) if (n !== undefined && !Number.isFinite(n)) throw Error(at + ': limits must be finite numbers.')
  if (typeof min === 'number' && typeof max === 'number' && min > max) throw Error(at + ': minimum exceeds maximum.')
  return { ...input, metric: m } as Rule
}

export function parsePolicy(value: unknown): Policy {
  fields(value, ['only', 'freeze', 'rules', 'quality'], 'Policy')
  const policy: Policy = {}
  for (const k of ['only', 'freeze'] as const) {
    const list = value[k]
    if (list === undefined) continue
    if (!Array.isArray(list)) throw Error(k + ': expected a list of IDs.')
    for (const id of list) selector(id, k)
    policy[k] = [...new Set<string>(list)]
  }
  if (value.quality !== undefined) {
    const q = value.quality
    if (q !== 'all' && q !== 'new' && q !== 'report') throw Error('Unknown quality mode.')
    policy.quality = q
  }
  if (value.rules !== undefined) {
    if (!Array.isArray(value.rules)) throw Error('Rules must be a list.')
    policy.rules = Array.from(value.rules, rule)
  }
  return policy
}

export function matches(pattern: string, id: string) {
  if (pattern === '*' || id === pattern) return true
  return pattern.endsWith('.*') && (id === pattern.slice(0, -2) || id.startsWith(pattern.slice(0, -1)))
}
