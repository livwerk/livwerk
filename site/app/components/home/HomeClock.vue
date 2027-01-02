<script setup lang="ts">
import type { Arbor } from '~/lib/home/gearing'
import { modules, read, sun } from '~/lib/home/modules'
import { dialed, pick, rowsOf } from '~/lib/home/rows'
import { useStory } from '~/lib/home/story'
import { HOME, apart } from '~/lib/home/teeth'
import type { Stage } from '~/lib/viewer/stage'

const links = read('train.js').split('\n').map(s => s.trim()).filter(s => /^drives\(/.test(s)).slice(0, 8)
const chain = links.map(text => /^drives\((\w+), (\w+)/.exec(text)!)
const linked = rowsOf(links.join('\n'))
const sized = rowsOf([...pick(read('gears.js'), /const GREAT/, /const MIDDLE/, /at\.middle = polar/).split('\n'), ...pick(read('train.js'), /drives\(great, middle/).split('\n')].map(s => s.trim()).join('\n'))
const imports = rowsOf(modules.map(m => m.line).join('\n'))
const owned = rowsOf(pick(sun, /^export default/, /const rays/, /const step/))
const merged = rowsOf([pick(sun, /const rays/), ...sun.split('\n').filter(l => /ring\('rim'/.test(l)), "    ring('halo', 0.0236, 0.0007, gold),"].map(s => s.trim()).join('\n'))

const { t } = useI18n()
const f = useFormat()
const localePath = useLocalePath()
const { story, clock, scene, touched, toggle, setTeeth, setRays } = useStory()
const host = ref<HTMLElement>()
const section = ref<HTMLElement>()
const drawn = ref(false)
const failed = ref(false)
const loose = computed(() => clock.value?.gearing.loose ?? [])
const gone = (id: string) => !!loose.value.find(a => a.id === id && story.out.includes(a.name))
const blocked = (id: string): Arbor | undefined => {
  for (let a = clock.value?.gearing.find(id), top: Arbor | undefined; ; a = a.from) {
    if (!a) return top
    if (gone(a.id)) top = a
  }
}
const pulled = computed(() => linked.map((row, i) => ({ ...row, state: gone(chain[i]![1]!) || gone(chain[i]![2]!) ? 'broken' as const : blocked(chain[i]![2]!) ? 'still' as const : undefined })))
const said = computed(() => {
  const last = story.out.at(-1), stop = blocked('second')
  if (!last) return t('home.clock.runs')
  if (!stop) return t('home.clock.spare', { name: last.toLowerCase() })
  return t(stop.from ? 'home.clock.gap' : 'home.clock.power', { name: stop.name.toLowerCase() })
})
const teethKnob = computed(() => ({ name: 'teeth', value: HOME, min: 12, max: 28, step: 1, note: t('home.clock.teeth.label') }))
const raysKnob = computed(() => ({ name: 'rays', value: 16, min: 8, max: 32, step: 4, note: t('home.clock.own.label') }))
const teethRows = computed(() => {
  const changed = story.teeth !== HOME ? 'lit' as const : undefined
  return [sized[0]!, { ...dialed(sized[1]!, /teeth: $/, story.teeth, teethKnob.value), state: 'lit' as const },
    { ...sized[2]!, note: t('home.clock.teeth.apart', { mm: apart(story.teeth) }), state: changed }, { ...sized[3]!, note: t('home.clock.teeth.ratio', { n: (38 / story.teeth).toFixed(2) }), state: changed }]
})
const drift = computed(() => {
  const n = story.teeth, m = Math.round(Math.abs(60 * (HOME / n - 1)))
  return t('home.clock.teeth.' + (n === HOME ? 'true' : n < HOME ? 'fast' : 'slow'), { n, m })
})
const importRows = computed(() => imports.map((row, i) => ({ ...row, id: modules[i]!.id, state: !story.over ? undefined : story.over === modules[i]!.id ? 'lit' as const : 'still' as const })))
const ownRows = computed(() => owned.map((row, i) => i === 1 ? { ...dialed(row, /rays = $/, story.rays, raysKnob.value), state: 'lit' as const } : row))
const mergedRows = computed(() => merged.map((row, i) => i === 0 ? { ...dialed(row, /rays = $/, story.rays, raysKnob.value), state: 'lit' as const, note: t('home.clock.keep.yours') } : i === 2 ? { ...row, state: 'added' as const, note: t('home.clock.keep.theirs') } : row))
let stage: Stage | undefined
let frame = 0
let seen: IntersectionObserver | undefined

const called = (arbor: { name: string }) => t(story.out.includes(arbor.name) ? 'home.clock.back' : 'home.clock.pull', { name: arbor.name.toLowerCase() })

function follow() {
  const box = host.value?.getBoundingClientRect()
  if (!box) return
  const line = innerWidth >= 1024 ? box.top + box.height / 2 : (box.bottom + innerHeight) / 2
  const mids = [...section.value!.querySelectorAll('.panel > div')].map((p) => { const r = p.getBoundingClientRect(); return r.top + r.height / 2 - line })
  const next = mids.findIndex(m => m > 0)
  story.scroll = next === 0 ? 0 : next < 0 ? mids.length - 1 : next - 1 + mids[next - 1]! / (mids[next - 1]! - mids[next]!)
}

async function start() {
  const [{ Stage: Make }, { Clock }, { interactOf }, reply] = await Promise.all([import('~/lib/viewer/stage'), import('~/lib/home/clock'), import('~/lib/viewer/operate'), fetch('/hero/orrery.glb')])
  if (!host.value || !reply.ok) throw new Error('model')
  stage = new Make(host.value, { format: f.length, embed: true, manual: true, known: () => false })
  stage.setDark(true)
  stage.set({ grid: false, dims: false })
  const model = await stage.load(await reply.arrayBuffer(), true)
  const view = stage.view(), data = model && interactOf(model.root)
  if (!view || !data || !model?.operator) throw new Error('train')
  stage.playing = false
  const made = clock.value = new Clock(view, model, data)
  const { canvas } = view
  const under = (e: PointerEvent) => { const box = canvas.getBoundingClientRect(); return scene.value === 0 ? made.under(e.clientX - box.left, e.clientY - box.top) : undefined }
  let held = { x: 0, y: 0 }
  canvas.addEventListener('pointermove', (e) => {
    if (e.buttons) return
    made.hover = under(e)
    canvas.style.cursor = made.hover ? 'pointer' : 'grab'
  })
  canvas.addEventListener('pointerleave', () => { made.hover = undefined })
  canvas.addEventListener('pointerdown', (e) => { held = { x: e.clientX, y: e.clientY } })
  canvas.addEventListener('pointerup', (e) => {
    const arbor = Math.hypot(e.clientX - held.x, e.clientY - held.y) < 6 && under(e)
    if (arbor) toggle(arbor.name)
  })
  let live = true, last = performance.now()
  seen = new IntersectionObserver(([e]) => { live = !!e?.isIntersecting; last = performance.now() })
  seen.observe(section.value!)
  const tick = (now: number) => {
    frame = requestAnimationFrame(tick)
    const dt = Math.min((now - last) / 1000, 0.05)
    last = now
    if (!live || dt <= 0) return
    follow()
    made.step(dt, story, host.value!.clientWidth, host.value!.clientHeight)
  }
  frame = requestAnimationFrame(tick)
  drawn.value = true
}

onMounted(() => void start().catch(() => { failed.value = true }))
onBeforeUnmount(() => {
  cancelAnimationFrame(frame)
  seen?.disconnect()
  stage?.dispose()
})
</script>

<template>
  <section ref="section" class="clock relative isolate bg-[#0c0f14] text-white">
    <div ref="host" class="canvas" :class="drawn ? 'opacity-100' : 'opacity-0'">
      <div class="scrim" :class="scene % 2 || scene === 4 ? 'opacity-100' : 'opacity-0'" />
      <div v-show="scene === 0">
        <button
          v-for="arbor in loose" :key="arbor.name" :ref="(el) => { if (el) clock?.tag(arbor.name, el as HTMLElement) }" type="button" :aria-pressed="story.out.includes(arbor.name)"
          class="mark cursor-pointer" :aria-label="called(arbor)" @click="toggle(arbor.name)"
        >
          <span class="dot" :class="!touched.pull && 'beat'" />
          <span class="tag" :class="!touched.pull && arbor.id === 'middle' && 'opacity-100!'">{{ called(arbor) }}</span>
        </button>
      </div>
      <div class="transition-opacity duration-500" :class="scene === 2 ? 'opacity-100' : 'pointer-events-none opacity-0'" aria-hidden="true">
        <span v-for="m in modules" :key="m.id" :ref="(el) => { if (el && clock) clock.tag(m.id, el as HTMLElement) }" class="mark" :class="m.id === 'hands' && 'edge'" @pointerenter="story.over = m.id" @pointerleave="story.over = ''"><span class="file" :class="story.over && (story.over === m.id ? 'on' : 'opacity-35')">{{ m.file }}</span></span>
      </div>
    </div>
    <div class="title page">
      <h1 class="text-[clamp(2.4rem,4.7vw,4.4rem)] leading-[1.02] font-semibold tracking-[-0.05em]">{{ t('home.clock.head') }}<br><em class="font-serif font-normal tracking-[-0.045em] [word-spacing:0.08em]">{{ t('home.clock.tail') }}</em></h1>
      <p class="mt-5 max-w-[30rem] leading-relaxed text-white/80 sm:text-lg">{{ t('home.clock.lead') }}</p>
    </div>
    <div class="panel first page row-start-2">
      <div>
        <p class="min-h-[3.2em] text-lg leading-snug font-medium" aria-live="polite">{{ said }}</p>
        <HomeClockCode class="mt-3" file="train.js" :rows="pulled" />
        <div class="mt-5 flex flex-wrap items-center gap-x-6 gap-y-3 font-semibold">
          <NuxtLink :to="localePath({ path: '/playground', query: { example: 'orrery' } })" class="go">{{ t('home.clock.open') }}<UIcon name="i-lucide-arrow-up-right" class="size-4" /></NuxtLink>
          <a href="#install" class="inline-flex items-center gap-2 hover:text-(--mark)">{{ t('home.install.link') }}<UIcon name="i-lucide-arrow-down" class="size-4" /></a>
        </div>
      </div>
    </div>
    <div class="panel page row-start-3">
      <div>
        <h2 class="head">{{ t('home.clock.teeth.title') }}</h2>
        <p class="body">{{ t('home.clock.teeth.body') }}</p>
        <HomeClockCode class="mt-6" file="gears.js  +  train.js" :rows="teethRows" @set="setTeeth" />
        <div class="mt-4 flex items-center gap-4">
          <input type="range" min="12" max="28" step="1" :value="story.teeth" :aria-label="t('home.clock.teeth.label')" class="h-8 min-w-0 flex-1 cursor-pointer accent-(--mark)" @input="setTeeth(Number(($event.target as HTMLInputElement).value))">
          <output class="w-8 text-end font-mono text-xl font-semibold text-(--mark)">{{ story.teeth }}</output>
        </div>
        <p class="mt-2 min-h-[3em] text-lg leading-snug font-medium" aria-live="polite">{{ drift }}</p>
      </div>
    </div>
    <div class="panel page row-start-4">
      <div>
        <h2 class="head">{{ t('home.clock.modules.title') }}</h2>
        <p class="body">{{ t('home.clock.modules.body') }}</p>
        <HomeClockCode class="mt-6" file="main.livwerk.js" :rows="importRows" @over="(id) => story.over = id" />
      </div>
    </div>
    <div class="panel page row-start-5">
      <div>
        <h2 class="head">{{ t('home.clock.own.title') }}</h2>
        <p class="body">{{ t('home.clock.own.body') }}</p>
        <p class="shell scroll-thin" tabindex="0"><span>$</span> livwerk add @livwerk/clock-hands</p>
        <HomeClockCode class="mt-3" file="packages/clock-hands/sun.js" :rows="ownRows" @set="setRays" />
        <div class="mt-4 flex items-center gap-4">
          <input type="range" min="8" max="32" step="4" :value="story.rays" :aria-label="t('home.clock.own.label')" class="h-8 min-w-0 flex-1 cursor-pointer accent-(--mark)" @input="setRays(Number(($event.target as HTMLInputElement).value))">
          <output class="w-8 text-end font-mono text-xl font-semibold text-(--mark)">{{ story.rays }}</output>
        </div>
      </div>
    </div>
    <div class="panel page row-start-6">
      <div>
        <h2 class="head">{{ t('home.clock.keep.title') }}</h2>
        <p class="body">{{ t('home.clock.keep.body', { n: story.rays }) }}</p>
        <p class="shell scroll-thin" tabindex="0"><span>$</span> livwerk update<br><i>updated @livwerk/clock-hands 1.0.0 → 1.1.0 (packages/clock-hands)<br>&nbsp; merged sun.js</i></p>
        <HomeClockCode class="mt-3" file="packages/clock-hands/sun.js" :rows="mergedRows" @set="setRays" />
        <p class="body">{{ t('home.clock.keep.share') }}</p>
        <div class="mt-5 flex flex-wrap items-center gap-x-6 gap-y-3 font-semibold">
          <NuxtLink :to="localePath('/parts')" class="go">{{ t('home.clock.keep.browse') }}<UIcon name="i-lucide-arrow-right" class="size-4" /></NuxtLink>
          <NuxtLink :to="localePath('/docs/packages')" class="hover:text-(--mark)">{{ t('home.clock.keep.docs') }}</NuxtLink>
        </div>
      </div>
    </div>
    <p v-if="failed" class="page absolute inset-x-0 bottom-3 text-sm text-white/70">{{ t('home.clock.failed') }}</p>
  </section>
</template>

<style scoped>
.clock { --top: 0rem; --room: 43svh; display: grid; grid-template: repeat(6, auto) / minmax(0, 1fr); --stage-top: #10151d; --stage-low: #07090d; }
.canvas { position: sticky; top: var(--top); grid-area: 2 / 1 / -1 / 1; align-self: start; height: var(--room); z-index: 1; overflow: hidden; transition: opacity 1s; box-shadow: 0 0.75rem 1rem #0c0f14; }
.scrim { display: none; position: absolute; inset: 0; pointer-events: none; transition: opacity 0.6s; background: linear-gradient(90deg, rgb(12 15 20 / 0.94) 22%, rgb(12 15 20 / 0.72) 36%, transparent 54%); }
.title { grid-area: 1 / 1; padding-block: 2rem 1rem; }
.title h1 { text-wrap: wrap; }
.panel { grid-column: 1; min-height: 82svh; display: grid; align-content: center; padding-block: 2rem; pointer-events: none; }
.panel > div { min-width: 0; max-width: 33rem; pointer-events: auto; }
.first { min-height: 0; padding-block: calc(var(--room) + 1rem) 3rem; }
.head { font-size: clamp(2rem, 3.9vw, 3.6rem); line-height: 1.04; font-weight: 600; letter-spacing: -0.045em; text-wrap: balance; }
.body { margin-top: 1rem; max-width: 30rem; line-height: 1.625; color: rgb(255 255 255 / 0.8); }
.shell { margin-top: 1.5rem; overflow-x: auto; border: 1px solid rgb(255 255 255 / 0.12); border-radius: 0.5rem; background: rgb(0 0 0 / 0.55); padding: 0.75rem 1rem; font: 0.78rem/1.75 var(--font-mono); white-space: nowrap; backdrop-filter: blur(12px); }
.shell span { color: var(--mark); }
.shell i { color: rgb(255 255 255 / 0.6); font-style: normal; }
.go { display: inline-flex; align-items: center; gap: 0.75rem; border-radius: 0.5rem; background: var(--mark); color: var(--on-mark); padding: 0.75rem 1.25rem; transition: background 0.15s; }
.go:hover { background: #fff; }
.mark { position: absolute; inset-inline-start: 0; top: 0; z-index: 2; width: 0; height: 0; }
.dot { position: absolute; width: 1.5rem; height: 1.5rem; margin: -0.75rem; border-radius: 99px; display: grid; place-items: center; }
.dot::before { content: ''; width: 0.5rem; height: 0.5rem; border-radius: 99px; background: var(--mark); box-shadow: 0 0 0 3px rgb(0 0 0 / 0.45); transition: transform 0.2s; }
.mark:hover .dot::before, .mark:focus-visible .dot::before { transform: scale(1.5); }
.beat::after { content: ''; position: absolute; inset: 0; border-radius: 99px; border: 2px solid var(--mark); animation: beat 1.8s ease-out infinite; }
.tag, .file { position: absolute; padding: 0.3rem 0.65rem; border-radius: 99px; background: rgb(0 0 0 / 0.72); font-size: 0.85rem; font-weight: 600; white-space: nowrap; transition: opacity 0.2s, background 0.2s; }
.tag { inset-inline-start: 1.1rem; top: -0.95rem; opacity: 0; pointer-events: none; }
.flip .tag { inset-inline: auto 1.1rem; }
.mark:hover .tag, .mark:focus-visible .tag { opacity: 1; }
.file { bottom: 0.3rem; transform: translateX(-50%); font: 500 0.75rem/1.4 var(--font-mono); }
.edge .file { transform: translateX(-82%); }
.on { background: var(--mark); color: var(--on-mark); }
@keyframes beat { from { transform: scale(0.5); opacity: 0.9; } to { transform: scale(1.7); opacity: 0; } }
@media (max-width: 639px) {
  .tag, .flip .tag { inset-inline: auto; top: -2.9rem; transform: translateX(-50%); }
  .file { font-size: 0.66rem; padding: 0.2rem 0.45rem; }
}
@media (min-width: 768px) { .clock { --top: var(--ui-header-height); } }
@media (min-width: 1024px) {
  .clock { --full: calc(100svh - var(--ui-header-height)); --room: var(--full); }
  .canvas { grid-row: 1 / -1; z-index: -1; box-shadow: none; }
  .scrim { display: block; }
  .title, .panel { z-index: 1; }
  .title { min-height: calc(var(--full) * 0.43); display: grid; align-content: end; padding-block: 2rem 1.2rem; pointer-events: none; }
  .title h1 { text-wrap: nowrap; }
  .panel { min-height: calc(var(--full) * 1.15); margin-top: 0; padding-block: 3rem; }
  .first { min-height: calc(var(--full) * 0.57); align-content: start; padding-block: 0 2rem; }
}
</style>
