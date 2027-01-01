<script setup lang="ts">
import { brand } from '~/brand'
import { packLink } from '~/lib/share'
import { paintLines } from '~/lib/source/paint'
import type { Stage } from '~/lib/viewer/stage'

const sources = import.meta.glob<string>('../../../examples/ripple-lamp/main.*.js', { eager: true, query: '?raw', import: 'default' })
const source = sources['../../../examples/ripple-lamp/main.livwerk.js'] ?? sources['../../../examples/ripple-lamp/main.forge.js']!
const { t } = useI18n()
const f = useFormat()
const mode = useColorMode()
const localePath = useLocalePath()
const lines = paintLines(source)
const { vars, sheet, glb, status, awake, busy, failed, show, set, warm, handoff } = useHero(source, '/hero/ripple-lamp')
const host = ref<HTMLElement>()
const drawn = ref(false)
const flat = ref(false)
const picked = ref('')
const hit = computed(() => (picked.value ? sheet.value.lines[picked.value]?.line : undefined))
const paramOf = (name: string) => sheet.value.params.find((p) => p.name === name)
const loading = computed(() => busy.value && awake.value && ['download', 'boot'].includes(status.value.stage))
const codePanel = ref<HTMLPreElement>()
const peaks = computed(() => vars.value.peaks ?? paramOf('peaks')?.value ?? 3)
watch([picked, hit] as const, ([, line]) => {
  const panel = codePanel.value
  if (!line || !panel) return
  const target = panel.querySelector('code')?.children.item(line - 1)
  if (target) panel.scrollTop += target.getBoundingClientRect().top - panel.getBoundingClientRect().top - panel.clientHeight / 2
}, { flush: 'post' })
let stage: Stage | undefined

onMounted(async () => {
  try {
    const [{ Stage: Make }] = await Promise.all([import('~/lib/viewer/stage'), show()])
    if (!host.value) return
    stage = new Make(host.value, {
      format: f.length,
      embed: true,
      known: (id) => !!sheet.value.lines[id],
      onPick: (id) => {
        picked.value = id
        stage!.highlight(id)
      },
    })
    stage.setDark(mode.value === 'dark')
    stage.set({ grid: false, dims: false })
    watch(glb, async (data) => {
      if (!data) return
      try {
        await stage!.load(data.slice(0), false)
        drawn.value = true
      } catch {
        flat.value = true
      }
    }, { immediate: true })
    watch(() => mode.value, (m) => nextTick(() => stage!.setDark(m === 'dark')))
  } catch {
    flat.value = true
  }
})
onBeforeUnmount(() => stage?.dispose())

function prepare() {
  void preloadRouteComponents(localePath('/playground'))
  void warm()
}

function link() {
  const hash = packLink({ name: 'ripple-lamp', entry: brand.entry, files: { [brand.entry]: source }, vars: vars.value })
  const view = stage?.view()
  handoff(hash, picked.value, view?.camera.position.clone().sub(view.controls.target).normalize().toArray())
  return navigateTo(localePath('/playground') + hash)
}
</script>

<template>
  <section id="try" class="page scroll-mt-16 pt-10 md:pt-14">
    <div class="mb-6 flex flex-wrap items-end justify-between gap-5">
      <div>
        <p class="eyebrow mb-3 text-muted">{{ t('home.lesson') }}</p>
        <h2 class="home-title">{{ t('home.live') }}</h2>
        <p class="mt-2 max-w-prose text-toned">{{ t('home.liveBody') }}</p>
      </div>
      <div class="flex items-center gap-1 rounded-full border border-accented p-1" role="group" :aria-label="t('home.choose')">
        <span class="mx-3 font-mono text-sm">peaks = {{ peaks }}</span>
        <button v-for="n in [3, 5, 7]" :key="n" type="button" :disabled="flat" :aria-pressed="peaks === n" class="size-11 cursor-pointer rounded-full font-mono transition-colors disabled:cursor-not-allowed" :class="peaks === n ? 'bg-(--mark) text-(--on-mark)' : 'hover:bg-accented'" @click="set('peaks', n)">{{ n }}</button>
      </div>
    </div>
    <div class="grid overflow-hidden rounded-xl border border-default lg:grid-cols-2">
      <div class="relative h-[62vw] max-h-[34rem] min-h-80 overflow-hidden bg-(--stage-low) lg:h-auto lg:max-h-none">
        <div ref="host" class="absolute inset-0 transition-opacity duration-500" :class="drawn ? 'opacity-100' : 'opacity-0'" />
        <img v-if="!drawn || flat" loading="lazy" :src="`/hero/ripple-lamp-${mode.value === 'dark' ? 'dark' : 'light'}.webp`" :alt="t('home.lampAlt')" class="absolute inset-0 size-full object-contain">
        <p v-if="flat" class="absolute inset-x-0 bottom-0 bg-default/90 p-3 text-sm">{{ t('home.fallback') }}</p>
        <div v-else-if="loading" class="absolute inset-x-0 bottom-0 bg-default/90 px-4 py-2.5 text-sm" role="status">
          <p class="flex justify-between gap-4 text-highlighted"><span>{{ t(status.stage === 'download' ? 'boot.download' : 'boot.start') }}</span><span v-if="status.stage === 'download'" class="figure">{{ f.percent(status.progress ?? 0) }}</span></p>
          <div class="mt-1.5 h-1 bg-accented"><span class="block h-full bg-inverted" :style="{ width: `${(status.progress ?? (status.stage === 'boot' ? 1 : 0)) * 100}%` }" /></div>
        </div>
        <p v-else-if="failed" class="absolute inset-x-0 bottom-0 bg-default/90 px-4 py-2.5 text-sm text-error">{{ failed }}</p>
        <div v-if="busy && !loading" class="absolute inset-x-0 top-0 h-0.5 overflow-hidden"><span class="busy block h-full w-1/3 bg-(--mark)" /></div>
      </div>
      <div class="min-w-0 bg-(--sheet)">
        <div class="flex min-h-11 flex-wrap items-center gap-x-4 border-b border-default ps-4 pe-2 text-sm">
          <p class="min-w-0 flex-1 truncate py-2 font-mono text-xs text-toned" aria-live="polite">{{ hit ? picked + ' → ' + brand.entry + ':' + hit : brand.entry }}</p>
          <UButton trailing-icon="i-lucide-arrow-right" @pointerenter="prepare" @focus="prepare" @click="link">{{ t('home.edit') }}</UButton>
        </div>
        <pre ref="codePanel" class="scroll-thin max-h-64 overflow-auto lg:max-h-[28rem] py-4 font-mono text-[0.78125rem] leading-[1.62]" tabindex="0" :aria-label="t('home.source')"><code class="block w-max min-w-full"><span v-for="(line, i) in lines" :key="i" class="block pe-6 ps-2" :class="hit === i + 1 && 'line-hit'"><span class="inline-block w-10 pe-4 text-end text-dimmed select-none">{{ i + 1 }}</span><template v-for="(b, j) in line" :key="j"><HomeKnob v-if="b.knob && b.knob.value !== undefined" :name="b.knob.name" :value="vars[b.knob.name] ?? b.knob.value" :param="paramOf(b.knob.name)" @set="(v) => set(b.knob!.name, v)" /><span v-else :style="b.look ? { color: `var(--code-token-${b.look})` } : undefined">{{ b.text }}</span></template></span></code></pre>
      </div>
    </div>
    <div class="mt-4 flex flex-wrap justify-between gap-3 text-sm text-toned">
      <p>{{ t('home.hint') }}</p>
      <NuxtLink :to="localePath({ path: '/playground', query: { example: 'tide-lamp' } })" class="inline-flex items-center gap-2 font-medium hover:underline">{{ t('home.nextLesson') }}<UIcon name="i-lucide-arrow-up-right" /></NuxtLink>
    </div>
  </section>
</template>
