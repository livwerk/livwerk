import type { ForgeParam, ForgeReport, ForgeRuntime, ForgeStatus, ForgeVar } from '~/forge/types'
import { brand } from '~/brand'

export interface HeroSheet {
  params: ForgeParam[]
  lines: ForgeReport['lines']
}

interface Handoff {
  hash: string
  runtime: ForgeRuntime | null
  glb: ArrayBuffer | null
  picked: string
  sheet: HeroSheet
  direction?: [number, number, number]
}

let pending: Handoff | undefined
let expiry: ReturnType<typeof setTimeout> | undefined

export function takeHero(hash: string) {
  if (pending?.hash !== hash) return
  clearTimeout(expiry)
  const handoff = pending
  pending = undefined
  return handoff
}

export function useHero(source: string, base: string) {
  const { locale } = useI18n()
  const vars = ref<Record<string, ForgeVar>>({})
  const sheet = shallowRef<HeroSheet>({ params: [], lines: {} })
  const glb = shallowRef<ArrayBuffer | null>(null)
  const status = ref<ForgeStatus>({ stage: 'idle' })
  const awake = ref(false)
  const busy = ref(false)
  const failed = ref('')
  let runtime: ForgeRuntime | null = null
  let detach: (() => void) | undefined
  let warming: Promise<void> | undefined
  let again = false
  let gone = false
  let handed = false
  let settle: ReturnType<typeof setTimeout> | undefined
  let sketch = true

  async function show() {
    const [bytes, info] = await Promise.all([
      fetch(`${base}.glb`).then((r) => (r.ok ? r.arrayBuffer() : null)),
      fetch(`${base}.json`).then((r) => (r.ok ? (r.json() as Promise<HeroSheet>) : null)),
    ])
    if (gone || glb.value) return
    if (info) sheet.value = info
    if (bytes) glb.value = bytes
  }

  async function wake() {
    awake.value = true
    status.value = { stage: 'download', progress: 0 }
    const { createForge } = await import('~/forge')
    if (gone || handed) return
    runtime = createForge({ locale: locale.value })
    detach = runtime.onStatus((s) => (status.value = s))
    await runtime.ready
  }

  function warm() {
    if (handed) return
    warming ??= wake().catch(error => {
      failed.value = String(error?.message ?? error)
      warming = undefined
      detach?.()
      runtime?.dispose()
      runtime = null
      awake.value = false
    })
    return warming
  }

  function handoff(hash: string, picked: string, direction?: Handoff['direction']) {
    clearTimeout(settle)
    handed = true
    clearTimeout(expiry)
    pending?.runtime?.dispose()
    detach?.()
    runtime?.stop()
    pending = { hash, runtime, glb: glb.value, picked, direction, sheet: sheet.value }
    runtime = null
    warming = undefined
    again = false
    expiry = setTimeout(() => {
      pending?.runtime?.dispose()
      pending = undefined
    }, 30000)
  }

  async function run(rough: boolean) {
    sketch = rough
    if (busy.value) {
      again = true
      return
    }
    busy.value = true
    try {
      do {
        again = false
        await warm()
        if (gone || !runtime) break
        const res = await runtime.run({ files: { [brand.entry]: source }, entry: brand.entry, vars: { ...vars.value }, sketch })
        if (gone) return
        if (res.glb) glb.value = res.glb
        if (res.report) sheet.value = { params: res.report.params, lines: res.report.lines }
        failed.value = res.error && !res.cancelled ? res.error.message : ''
      } while (again)
    } catch (e) {
      failed.value = String((e as Error)?.message ?? e)
    }
    busy.value = false
  }

  function set(name: string, value: ForgeVar) {
    vars.value = { ...vars.value, [name]: value }
    clearTimeout(settle)
    run(true)
    settle = setTimeout(() => run(false), 300)
  }

  onBeforeUnmount(() => {
    gone = true
    clearTimeout(settle)
    detach?.()
    runtime?.dispose()
  })

  return { vars, sheet, glb, status, awake, busy, failed, show, set, warm, handoff }
}
