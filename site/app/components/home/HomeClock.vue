<script setup lang="ts">
import { paintLines } from '~/lib/source/paint'
import type { Arbor, Gearing } from '~/lib/home/gearing'
import type { Stage } from '~/lib/viewer/stage'

const file = 'train.js'
const source = Object.values(import.meta.glob<string>('../../../examples/orrery/train.js', { eager: true, query: '?raw', import: 'default' }))[0]!
const links = source.split('\n').map(s => s.trim()).filter(s => /^drives\(/.test(s)).slice(0, 8).map((text) => {
  const [, from, to] = /^drives\((\w+), (\w+)/.exec(text)!
  return { text, from: from!, to: to! }
})
const painted = paintLines(links.map(l => l.text).join('\n'))

const { t } = useI18n()
const f = useFormat()
const localePath = useLocalePath()
const host = ref<HTMLElement>()
const section = ref<HTMLElement>()
const marks = ref<HTMLButtonElement[]>([])
const drawn = ref(false)
const failed = ref(false)
const touched = ref(false)
const gearing = shallowRef<Gearing>()
const out = ref<string[]>([])
const loose = computed(() => gearing.value?.loose ?? [])
const gap = (name: string) => { void out.value; return gearing.value?.gap(gearing.value.find(name)) }
const gone = (name: string) => { void out.value; return !!gearing.value?.find(name)?.loose }
const rows = computed(() => links.map((l, i) => ({ line: painted[i]!, broken: gone(l.from) || gone(l.to), still: !!gap(l.to) })))
const said = computed(() => {
  const last = out.value.at(-1), stop = gap('second')
  if (!last) return t('home.clock.runs')
  if (!stop) return t('home.clock.spare', { name: last.toLowerCase() })
  return t(stop.from ? 'home.clock.gap' : 'home.clock.power', { name: stop.name.toLowerCase() })
})
let stage: Stage | undefined
let frame = 0
let watcher: ResizeObserver | undefined
let seen: IntersectionObserver | undefined

function toggle(arbor?: Arbor) {
  if (!arbor || !gearing.value) return
  gearing.value.toggle(arbor)
  touched.value = true
  out.value = [...out.value.filter(n => n !== arbor.name), ...(arbor.loose ? [arbor.name] : [])]
}

async function start() {
  const [{ Stage: Make }, { Gearing: Train }, { interactOf }, { boxOf }, THREE, reply] = await Promise.all([
    import('~/lib/viewer/stage'), import('~/lib/home/gearing'), import('~/lib/viewer/operate'), import('~/lib/viewer/model'), import('three'), fetch('/hero/orrery.glb'),
  ])
  if (!host.value || !reply.ok) throw new Error('model')
  stage = new Make(host.value, { format: f.length, embed: true, manual: true, known: () => false })
  stage.setDark(true)
  stage.set({ grid: false, dims: false })
  const model = await stage.load(await reply.arrayBuffer(), true)
  const view = stage.view(), data = model && interactOf(model.root)
  if (!view || !data || !model?.operator) throw new Error('train')
  stage.playing = false
  const train = gearing.value = new Train(data, model.operator)
  const { camera, controls, canvas } = view
  stage.orient([-0.36, 0.13, 1])
  const reach = camera.position.clone().sub(controls.target)
  Object.assign(controls, { minPolarAngle: 1.05, maxPolarAngle: 1.6, minAzimuthAngle: -1.1, maxAzimuthAngle: 0.9 })
  const fit = () => {
    const { clientWidth: w, clientHeight: h } = host.value!, wide = w >= 1024
    camera.position.copy(controls.target).addScaledVector(reach, wide ? 0.9 : 0.94)
    camera.setViewOffset(w, h, wide ? -w * 0.215 : 0, wide ? h * 0.045 : h * 0.02, w, h)
    controls.update()
    view.touch()
  }
  watcher = new ResizeObserver(fit)
  watcher.observe(host.value)

  const wheels = train.loose.map((arbor) => {
    const own = [...model.parts].filter(([name]) => train.ownerOf(name) === arbor).flatMap(([, list]) => list)
    const mats: InstanceType<typeof THREE.MeshStandardMaterial>[] = []
    for (const o of own) o.traverse((m) => {
      if (m instanceof THREE.Mesh && m.material instanceof THREE.MeshStandardMaterial) mats.push(m.material = m.material.clone())
    })
    return { arbor, mats, radius: boxOf(own).getSize(new THREE.Vector3()).x / 2, x: 0, y: 0, r: 0, far: 0 }
  })
  const under = (e: PointerEvent) => {
    const box = canvas.getBoundingClientRect()
    return wheels.filter(w => Math.hypot(e.clientX - box.left - w.x, e.clientY - box.top - w.y) < Math.max(w.r, 22)).sort((a, b) => a.far - b.far)[0]?.arbor
  }
  let over: Arbor | undefined, held = { x: 0, y: 0 }
  canvas.addEventListener('pointermove', (e) => {
    if (e.buttons) return
    over = under(e)
    canvas.style.cursor = over ? 'pointer' : 'grab'
  })
  canvas.addEventListener('pointerleave', () => { over = undefined })
  canvas.addEventListener('pointerdown', (e) => { held = { x: e.clientX, y: e.clientY } })
  canvas.addEventListener('pointerup', (e) => { if (Math.hypot(e.clientX - held.x, e.clientY - held.y) < 6) toggle(under(e)) })

  let live = true, last = performance.now()
  seen = new IntersectionObserver(([e]) => { live = !!e?.isIntersecting; last = performance.now() })
  seen.observe(section.value!)
  const spot = new THREE.Vector3()
  const calm = matchMedia('(prefers-reduced-motion: reduce)').matches
  const tick = (now: number) => {
    frame = requestAnimationFrame(tick)
    const dt = Math.min((now - last) / 1000, 0.05)
    last = now
    if (!live || dt <= 0) return
    if (!calm || touched.value) train.step(dt)
    view.touch()
    const { clientWidth: w, clientHeight: h } = host.value!
    wheels.forEach((wheel, i) => {
      for (const m of wheel.mats) m.emissive.setRGB(0.32, 0.2, 0.05).multiplyScalar(wheel.arbor === over ? 1 : 0)
      train.spot(wheel.arbor, spot)
      wheel.far = spot.distanceTo(camera.position)
      wheel.r = wheel.radius / wheel.far / Math.tan(THREE.MathUtils.degToRad(camera.fov / 2)) * h / 2
      spot.project(camera)
      wheel.x = ((spot.x + 1) / 2) * w
      wheel.y = ((1 - spot.y) / 2) * h
      const mark = marks.value[i]
      if (!mark) return
      mark.classList.toggle('flip', wheel.x > w - 230)
      mark.style.transform = `translate(${wheel.x}px, ${wheel.y}px)`
    })
  }
  frame = requestAnimationFrame(tick)
  drawn.value = true
}

onMounted(() => void start().catch(() => { failed.value = true }))
onBeforeUnmount(() => {
  cancelAnimationFrame(frame)
  watcher?.disconnect()
  seen?.disconnect()
  stage?.dispose()
})
</script>

<template>
  <section ref="section" class="clock relative isolate overflow-hidden bg-[#0c0f14] text-white">
    <div ref="host" class="canvas absolute inset-x-0 -z-10 transition-opacity duration-1000" :class="drawn ? 'opacity-100' : 'opacity-0'">
      <button
        v-for="(arbor, i) in loose" :key="arbor.name" :ref="(el) => { if (el) marks[i] = el as HTMLButtonElement }" type="button" :aria-pressed="out.includes(arbor.name)"
        class="mark group absolute start-0 top-0 z-10 cursor-pointer" :aria-label="t(out.includes(arbor.name) ? 'home.clock.back' : 'home.clock.pull', { name: arbor.name.toLowerCase() })" @click="toggle(arbor)"
      >
        <span class="dot" :class="!touched && 'beat'" />
        <span class="tag" :class="!touched && arbor.name === 'Middle wheel' && 'opacity-100!'">{{ t(out.includes(arbor.name) ? 'home.clock.back' : 'home.clock.pull', { name: arbor.name.toLowerCase() }) }}</span>
      </button>
    </div>
    <div class="page pointer-events-none grid min-h-[inherit] grid-cols-[minmax(0,1fr)] content-between gap-8 py-10 sm:py-12 lg:grid-cols-[minmax(0,33rem)] lg:content-center lg:gap-8">
      <div>
        <h1 class="text-[clamp(2.4rem,4.7vw,4.4rem)] leading-[1.02] font-semibold tracking-[-0.05em]">{{ t('home.clock.head') }}<br><em class="font-serif font-normal tracking-[-0.045em] [word-spacing:0.08em]">{{ t('home.clock.tail') }}</em></h1>
        <p class="mt-5 max-w-[30rem] leading-relaxed text-white/80 sm:text-lg">{{ t('home.clock.lead') }}</p>
      </div>
      <div class="pointer-events-auto max-w-[33rem] max-lg:mt-[96vw] sm:max-lg:mt-[72vw]">
        <p class="min-h-[3.2em] text-lg leading-snug font-medium" aria-live="polite">{{ said }}</p>
        <div class="mt-3 overflow-hidden rounded-lg border border-white/12 bg-black/45 backdrop-blur-md">
          <p class="border-b border-white/10 px-4 py-2 font-mono text-xs text-white/60">{{ file }}</p>
          <pre class="dark scroll-thin overflow-x-auto py-3 font-mono text-[0.78rem] leading-[1.75]" tabindex="0"><code class="block w-max min-w-full"><span v-for="(row, i) in rows" :key="i" class="row" :class="[row.broken && 'broken', row.still && !row.broken && 'still']"><span v-for="(b, j) in row.line" :key="j" :style="b.look && !row.broken ? { color: `var(--code-token-${b.look})` } : undefined">{{ b.text }}</span></span></code></pre>
        </div>
        <div class="mt-5 flex flex-wrap items-center gap-x-6 gap-y-3 font-semibold">
          <NuxtLink :to="localePath({ path: '/playground', query: { example: 'orrery' } })" class="inline-flex items-center gap-3 rounded-lg bg-(--mark) px-5 py-3 text-(--on-mark) transition-colors hover:bg-white">{{ t('home.clock.open') }}<UIcon name="i-lucide-arrow-up-right" class="size-4" /></NuxtLink>
          <a href="#install" class="inline-flex items-center gap-2 hover:text-(--mark)">{{ t('home.install.link') }}<UIcon name="i-lucide-arrow-down" class="size-4" /></a>
        </div>
      </div>
    </div>
    <p v-if="failed" class="page absolute inset-x-0 bottom-3 text-sm text-white/70">{{ t('home.clock.failed') }}</p>
  </section>
</template>

<style scoped>
.clock { min-height: min(58rem, max(42rem, calc(100svh - var(--ui-header-height)))); --stage-top: #10151d; --stage-low: #07090d; }
.clock h1 { text-wrap: wrap; }
.canvas { inset-block: 0; }
.flip .tag { inset-inline: auto 1.1rem; }
.mark { width: 0; height: 0; }
.dot { position: absolute; width: 1.5rem; height: 1.5rem; margin: -0.75rem; border-radius: 99px; display: grid; place-items: center; }
.dot::before { content: ''; width: 0.5rem; height: 0.5rem; border-radius: 99px; background: var(--mark); box-shadow: 0 0 0 3px rgb(0 0 0 / 0.45); transition: transform 0.2s; }
.mark:hover .dot::before, .mark:focus-visible .dot::before { transform: scale(1.5); }
.beat::after { content: ''; position: absolute; inset: 0; border-radius: 99px; border: 2px solid var(--mark); animation: beat 1.8s ease-out infinite; }
.tag { position: absolute; inset-inline-start: 1.1rem; top: -0.95rem; padding: 0.3rem 0.65rem; border-radius: 99px; background: rgb(0 0 0 / 0.72); font-size: 0.85rem; font-weight: 600; white-space: nowrap; opacity: 0; transition: opacity 0.2s; pointer-events: none; }
.mark:hover .tag, .mark:focus-visible .tag { opacity: 1; }
.row { display: block; padding-inline: 1rem; border-inline-start: 2px solid transparent; transition: opacity 0.35s, background 0.35s; }
.still { opacity: 0.32; }
.broken { border-color: var(--mark); background: rgb(228 237 78 / 0.13); color: var(--mark); text-decoration: line-through; text-decoration-thickness: 1px; }
@keyframes beat { from { transform: scale(0.5); opacity: 0.9; } to { transform: scale(1.7); opacity: 0; } }
@media (min-width: 1024px) {
  .clock h1 { text-wrap: nowrap; }
}
@media (max-width: 639px) {
  .tag, .flip .tag { inset-inline: auto; top: -2.9rem; transform: translateX(-50%); }
}
@media (max-width: 1023px) {
  .canvas { inset-block: auto; top: 12.5rem; height: 108vw; mask-image: linear-gradient(transparent, #000 14%, #000 84%, transparent); }
}
@media (min-width: 640px) and (max-width: 1023px) {
  .canvas { height: 84vw; }
}
</style>
