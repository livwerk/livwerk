<script setup lang="ts">
import type { WorldShow } from '~/lib/viewer/world/show'

const { t } = useI18n()
const route = useRoute()
const host = ref<HTMLElement>()
const problem = ref('')
const ready = ref(false)
const walking = ref(false)
const detail = ref(false)
const report = shallowRef<ReturnType<WorldShow['world']['report']>>()
let show: WorldShow | undefined
let timer: ReturnType<typeof setInterval> | undefined
let gone = false

const number = (name: string) => Number(route.query[name]) || undefined
const fail = (cause: unknown) => {
  problem.value = cause instanceof Error ? cause.message : String(cause)
  show?.dispose()
  show = undefined
}
function walk() {
  if (!show) return
  show.pilot.walking = walking.value = !show.pilot.walking
  show.live.canvas.focus()
}

onMounted(async () => {
  const from = typeof route.query.src === 'string' ? route.query.src : ''
  if (!from) return fail(t('world.missing'))
  try {
    const [{ WorldShow }, { FileSource }] = await Promise.all([import('~/lib/viewer/world/show'), import('~/lib/viewer/world/source')])
    if (gone || !host.value) return
    const made = await WorldShow.open(host.value, new FileSource(from), fail, { budget: number('budget'), error: number('error') })
    if (gone) return made.dispose()
    show = made
    made.remember(from)
    ready.value = true
    timer = setInterval(() => {
      if (!show) return
      walking.value = show.pilot.walking
      if (detail.value) report.value = show.world.report()
    }, 500)
  } catch (e) { fail(e) }
})
onBeforeUnmount(() => {
  gone = true
  clearInterval(timer)
  show?.dispose()
})
</script>

<template>
  <section class="relative h-dvh overflow-hidden bg-neutral-950 text-white" :aria-label="t('world.title')">
    <div ref="host" class="absolute inset-0" />
    <div v-if="problem || !ready" role="status" class="absolute inset-0 grid place-items-center p-6 text-center">
      <p class="max-w-md">{{ problem || t('world.loading') }}</p>
    </div>
    <template v-else>
      <div class="absolute start-3 top-3 flex gap-1">
        <button type="button" class="cursor-pointer rounded-md bg-black/70 px-3 py-2 text-xs hover:bg-black" :aria-pressed="walking" @click="walk">{{ t(walking ? 'world.fly' : 'world.walk') }}</button>
        <button type="button" class="cursor-pointer rounded-md bg-black/70 px-3 py-2 text-xs hover:bg-black" :aria-pressed="detail" @click="detail = !detail">{{ t('world.report') }}</button>
      </div>
      <p class="pointer-events-none absolute start-3 bottom-3 rounded-md bg-black/70 px-3 py-1 text-xs">{{ t('world.keys') }}</p>
      <dl v-if="detail && report" class="figure absolute end-3 top-3 grid grid-cols-[auto_auto] gap-x-4 gap-y-1 rounded-md bg-black/75 p-3 text-xs">
        <dt>{{ t('world.tiles') }}</dt><dd>{{ report.tiles.shown }} + {{ report.tiles.loading }}</dd>
        <dt>{{ t('world.memory') }}</dt><dd>{{ report.memory.usedMB }} / {{ report.memory.budgetMB }} MB</dd>
        <dt>{{ t('world.triangles') }}</dt><dd>{{ (report.copies.triangles / 1e6).toFixed(1) }} M</dd>
        <dt>{{ t('world.wait') }}</dt><dd>{{ report.wait.middle }} / {{ report.wait.worst }} ms</dd>
        <dt>{{ t('world.frame') }}</dt><dd>{{ report.frames.middle }} / {{ report.frames.p95 }} ms</dd>
        <dt>{{ t('world.late') }}</dt><dd>{{ report.late }}</dd>
      </dl>
    </template>
  </section>
</template>
