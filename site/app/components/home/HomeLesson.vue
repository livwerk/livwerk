<script setup lang="ts">
import { paintLines } from '~/lib/source/paint'
import { graft } from '~/lib/viewer/graft'
import type { Stage } from '~/lib/viewer/stage'

const entry = 'main.livwerk.js'
const source = (import.meta.glob<string>('../../../examples/supercar/main.livwerk.js', { eager: true, query: '?raw', import: 'default' }))['../../../examples/supercar/main.livwerk.js']!
const counts = [5, 7, 10, 14]
const { t } = useI18n()
const f = useFormat()
const mode = useColorMode()
const localePath = useLocalePath()
const router = useRouter()
const { vars, sheet, model, patch, project, status, busy, failed, took, open, show, set, warm, handoff } = useLesson('supercar', 'wheels')
const section = ref<HTMLElement>()
const host = ref<HTMLElement>()
const codePanel = ref<HTMLPreElement>()
const drawn = ref(false)
const flat = ref(false)
const fetching = ref(false)
const picked = ref('')
const file = ref(entry)
const hit = computed(() => (picked.value ? sheet.value.lines[picked.value] : undefined))
const marked = computed(() => (hit.value?.file === file.value ? hit.value.line : undefined))
const lines = computed(() => paintLines(file.value === entry ? source : (project.value?.files[file.value] ?? '')))
const spokes = computed(() => Number(vars.value.spokes ?? 10))
const param = computed(() => sheet.value.params.find((p) => p.name === 'spokes'))
const loading = computed(() => busy.value && ['download', 'boot'].includes(status.value.stage))
const wide = ref(false)
let stage: Stage | undefined
let turn = 0

watch([file, marked, lines], ([, line]) => {
  const panel = codePanel.value
  const target = line && panel?.querySelector('code')?.children.item(line - 1)
  if (panel) panel.scrollTop = target ? panel.scrollTop + target.getBoundingClientRect().top - panel.getBoundingClientRect().top - panel.clientHeight / 2 : 0
}, { flush: 'post' })

async function pick(id: string) {
  picked.value = id
  stage?.highlight(id)
  const at = sheet.value.lines[id]
  if (!at) return
  if (at.file !== entry) await open()
  if (picked.value === id) file.value = at.file
}

function back() {
  picked.value = ''
  file.value = entry
  stage?.highlight('')
}

function frame() {
  const view = stage?.view()
  if (!view) return
  const { position } = view.camera, { target } = view.controls, away = position.distanceTo(target)
  target.y -= 0.12
  target.z += 0.1
  position.set(-1, 0.3, 0.86).setLength(away * 0.74).add(target)
  view.controls.update()
}

async function start() {
  if (fetching.value || drawn.value) return
  fetching.value = true
  try {
    const [{ Stage: Make }] = await Promise.all([import('~/lib/viewer/stage'), show()])
    if (!host.value) return
    stage = new Make(host.value, { format: f.length, embed: true, known: (id) => !!sheet.value.lines[id], onPick: (id) => void pick(id) })
    stage.setDark(mode.value === 'dark')
    stage.set({ grid: false, dims: false })
    if (!model.value) throw new Error('model')
    await stage.load(model.value, true)
    model.value = null
    frame()
    drawn.value = true
  } catch {
    flat.value = true
  }
  fetching.value = false
}

watch(patch, async (data) => {
  const view = stage?.view()
  if (!data || !view?.model) return
  const mine = ++turn
  await graft(view.model, data, () => mine === turn)
  if (mine === turn) stage?.highlight(picked.value, true)
})
watch(() => mode.value, (m) => nextTick(() => stage?.setDark(m === 'dark')))

onMounted(() => {
  wide.value = matchMedia('(pointer: fine)').matches && !(navigator as { connection?: { saveData?: boolean } }).connection?.saveData
  if (!wide.value) return
  const watcher = new IntersectionObserver(([seen]) => {
    if (!seen?.isIntersecting) return
    watcher.disconnect()
    void start()
  }, { rootMargin: '500px' })
  watcher.observe(section.value!)
  onBeforeUnmount(() => watcher.disconnect())
})
onBeforeUnmount(() => {
  turn++
  stage?.dispose()
})

const editor = computed(() => localePath({ path: '/playground', query: { example: 'supercar', ...(spokes.value === 10 ? {} : { spokes: spokes.value }) } }))

function prepare() {
  void preloadRouteComponents(editor.value)
  warm()
}

function leave(e: MouseEvent) {
  if (e.button || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return
  const view = drawn.value ? stage?.view() : undefined
  handoff(new URL(router.resolve(editor.value).href, location.origin).search, picked.value, view?.camera.position.clone().sub(view.controls.target).normalize().toArray())
}
</script>

<template>
  <section id="try" ref="section" class="page scroll-mt-16 pt-10 md:pt-14">
    <div class="mb-6 flex flex-wrap items-end justify-between gap-5">
      <div>
        <p class="eyebrow mb-3 text-muted">{{ t('home.lesson') }}</p>
        <h2 class="home-title">{{ t('home.live') }}</h2>
        <p class="mt-2 max-w-prose text-toned">{{ t('home.liveBody') }}</p>
      </div>
      <div class="flex items-center gap-1 rounded-full border border-accented p-1" role="group" :aria-label="t('home.choose')">
        <span class="mx-3 font-mono text-sm">spokes = {{ spokes }}</span>
        <button v-for="n in counts" :key="n" type="button" :disabled="!drawn" :aria-pressed="spokes === n" class="size-11 cursor-pointer rounded-full font-mono transition-colors disabled:cursor-not-allowed disabled:opacity-50" :class="spokes === n ? 'bg-(--mark) text-(--on-mark)' : 'hover:bg-accented'" @click="set('spokes', n)">{{ n }}</button>
      </div>
    </div>
    <div class="grid overflow-hidden rounded-xl border border-default lg:grid-cols-[1.55fr_1fr]">
      <div class="relative h-[62vw] max-h-[36rem] min-h-72 overflow-hidden bg-(--stage-low) lg:h-[36rem]">
        <img loading="lazy" src="/hero/supercar-light.webp" :alt="t('home.carAlt')" class="absolute inset-0 size-full object-cover dark:hidden">
        <img loading="lazy" src="/hero/supercar-dark.webp" :alt="t('home.carAlt')" class="absolute inset-0 hidden size-full object-cover dark:block">
        <div ref="host" class="absolute inset-0 transition-opacity duration-500" :class="drawn ? 'opacity-100' : 'opacity-0'" />
        <p v-if="flat" class="absolute inset-x-0 bottom-0 bg-default/90 p-3 text-sm">{{ t('home.fallback') }}</p>
        <button v-else-if="!drawn && !wide && !fetching" type="button" class="absolute inset-x-0 bottom-5 mx-auto flex w-max cursor-pointer items-center gap-2 rounded-full bg-(--mark) px-5 py-3 text-sm font-semibold text-(--on-mark)" @click="start"><UIcon name="i-lucide-box" />{{ t('home.load') }}</button>
        <div v-else-if="loading" class="absolute inset-x-0 bottom-0 bg-default/90 px-4 py-2.5 text-sm" role="status">
          <p class="flex justify-between gap-4 text-highlighted"><span>{{ t(status.stage === 'download' ? 'boot.download' : 'boot.start') }}</span><span v-if="status.stage === 'download'" class="figure">{{ f.percent(status.progress ?? 0) }}</span></p>
          <div class="mt-1.5 h-1 bg-accented"><span class="block h-full bg-inverted" :style="{ width: `${(status.progress ?? (status.stage === 'boot' ? 1 : 0)) * 100}%` }" /></div>
        </div>
        <p v-else-if="failed" class="absolute inset-x-0 bottom-0 bg-default/90 px-4 py-2.5 text-sm text-error" role="alert">{{ failed }}</p>
        <p v-else-if="busy || took" class="pointer-events-none absolute start-4 bottom-4 rounded-full bg-default/90 px-3.5 py-1.5 text-sm text-highlighted" role="status">{{ busy ? t('home.building') : t('home.built', { time: f.time(took * 1000) }) }}</p>
        <div v-if="(busy && !loading) || fetching" class="absolute inset-x-0 top-0 h-0.5 overflow-hidden"><span class="busy block h-full w-1/3 bg-(--mark)" /></div>
      </div>
      <div class="flex min-w-0 flex-col border-t border-default bg-(--sheet) lg:h-[36rem] lg:border-s lg:border-t-0">
        <div class="flex min-h-11 items-center gap-x-3 border-b border-default ps-4 pe-2 text-sm">
          <button v-if="file !== entry" type="button" class="-ms-1 grid size-7 shrink-0 cursor-pointer place-items-center rounded-sm hover:bg-accented" :aria-label="t('home.back')" @click="back"><UIcon name="i-lucide-arrow-left" /></button>
          <p class="min-w-0 flex-1 truncate py-2 font-mono text-xs text-toned" aria-live="polite">{{ hit ? picked.split('.').at(-1) + ' → ' + hit.file + ':' + hit.line : entry }}</p>
          <UButton :to="editor" trailing-icon="i-lucide-arrow-right" @pointerenter="prepare" @focus="prepare" @click="leave">{{ t('home.edit') }}</UButton>
        </div>
        <pre ref="codePanel" class="scroll-thin max-h-72 min-h-0 flex-1 overflow-auto py-4 font-mono text-[0.78125rem] leading-[1.62] lg:max-h-none" tabindex="0" :aria-label="t('home.source')"><code class="block w-max min-w-full"><span v-for="(line, i) in lines" :key="file + i" class="block pe-6 ps-2" :class="marked === i + 1 && 'line-hit'"><span class="inline-block w-10 pe-4 text-end text-dimmed select-none">{{ i + 1 }}</span><template v-for="(b, j) in line" :key="j"><HomeKnob v-if="drawn && file === entry && b.knob?.name === 'spokes'" name="spokes" :value="spokes" :param="param" @set="(v, live) => live || set('spokes', v)" /><span v-else :style="b.look || b.knob ? { color: `var(--code-token-${b.look ?? 'constant'})` } : undefined">{{ b.text }}</span></template></span></code></pre>
      </div>
    </div>
    <div class="mt-4 flex flex-wrap justify-between gap-3 text-sm text-toned">
      <p>{{ t('home.hint') }}</p>
      <NuxtLink :to="localePath({ path: '/playground', query: { example: 'tide-lamp' } })" class="inline-flex items-center gap-2 font-medium hover:underline">{{ t('home.nextLesson') }}<UIcon name="i-lucide-arrow-up-right" /></NuxtLink>
    </div>
  </section>
</template>
