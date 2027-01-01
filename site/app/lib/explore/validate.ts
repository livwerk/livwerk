import type { ForgeReport } from '~/forge/types'
import { differences } from '../review/diff'
import { snapshot, type Snapshot } from '../review/snapshot'
import type { Variant } from './variants'

export interface Result {
  size?: number[]
  triangles?: number
  kinds?: string[]
  blocked?: string
  affected?: string[]
  diagnostics?: string[]
}

export async function validate(base: Snapshot, glb: ArrayBuffer, report: ForgeReport, id: string, variant: Variant): Promise<Result> {
  const before = base.report
  const previous = new Map(before.objects.map(o => [o.id,o]))
  const current = new Map(report.objects.map(o => [o.id,o]))
  if (current.size !== report.objects.length || previous.size !== before.objects.length || current.size !== previous.size || before.objects.some(o => !current.has(o.id))) {
    return { blocked:'Part identities changed. Check naming and shared generators.' }
  }
  const object = current.get(id)
  if (!object || !object.tris || object.size.some(n => !Number.isFinite(n))) return {blocked:'Missing or empty result.'}
  if (JSON.stringify(report.params) !== JSON.stringify(before.params)) return {blocked:'The exposed controls changed.'}
  const next = await snapshot(glb,report)
  try {
    const changes = differences(base,next)
    const affected = new Set(changes.filter(c => c.id !== id).map(c => c.id))
    for (const [key,o] of current) {
      const prev = previous.get(key)!
      if (key !== id && (prev.tris !== o.tris || JSON.stringify(prev.size) !== JSON.stringify(o.size))) affected.add(key)
    }
    const mine = changes.find(c => c.id === id)
    const stats = {size:object.size, triangles:object.tris, kinds:mine?.kinds}
    if (affected.size) return {...stats, blocked:'Would change other parts.', affected:[...affected]}
    if (!mine?.before || !mine.after || !mine.kinds.includes(variant.kind === 'shape' ? 'Deformed' : 'Material')) {
      return {...stats, blocked:'No verified ' + variant.kind + ' change. Check symmetry or later overrides.'}
    }
    const messages = (r: ForgeReport) => [...r.warnings, ...r.issues.map(i => i.text || [i.kind,i.who,i.with].filter(Boolean).join(' · '))]
    const old = new Set(messages(before))
    return { ...stats, diagnostics:messages(report).filter(text => !old.has(text)) }
  } finally { next.dispose() }
}
