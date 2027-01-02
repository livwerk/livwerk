<script setup lang="ts">
import { useMediaQuery } from '@vueuse/core'
import { examples } from '~/lib/examples'
import { save } from '~/lib/zip'
import { useProject } from '~/stores/project'
import { usePrefs } from '~/stores/prefs'
import { useRun } from '~/stores/run'
import { useRecording } from '~/lib/history/record'
import { useTeam } from '~/lib/team/watch'
import { useGuard } from '~/lib/guard/watch'
import { useMarket } from '~/lib/market/watch'

const { t, locale } = useI18n()
const files = useProject()
const run = useRun()
const prefs = usePrefs()
useRecording()
useTeam()
useGuard()
useMarket()
const door = useDoor()
const toast = useToast()
const wide = useMediaQuery('(min-width: 900px)')
const showProjects = ref(false)
const showExamples = ref(false)
const arrived = ref(false)
const showShare = ref(false)
const showKeys = ref(false)
const picker = ref<HTMLInputElement>()
const stage = ref<{ look(v: string): void; focus(): void; picture(): Promise<Blob | null> | undefined }>()
const out = ref<'problems' | 'console'>('problems')
const tool = ref('Preview')
const side = ref<'params' | 'parts' | 'tools'>('params')
const page = ref<'params' | 'code' | 'problems' | 'console' | 'parts' | 'tools'>('params')
const dragging = ref(false)
const typing = ref(false)
const tall = ref('')

const worldly = computed(() => run.report ? !!run.report.worlds : !run.error && /\bworld\s*\(\s*["'`]/.test(files.project.files[files.project.entry] ?? ''))
const badCount = computed(() => (run.error ? 1 : 0) + run.issues.length + run.warnings.length)
const outTabs = computed(() => [
  { id: 'problems' as const, label: t('dock.problems'), count: badCount.value, bad: !!run.error },
  { id: 'console' as const, label: t('dock.console'), count: run.logs.length },
])
const sideTabs = computed(() => [
  { id: 'params' as const, label: t('dock.params') },
  { id: 'parts' as const, label: t('dock.parts'), count: run.report?.objects.length },
  { id: 'tools' as const, label: 'Tools' },
])
const pageTabs = computed(() => [{ id: 'params' as const, label: t('dock.params') }, { id: 'code' as const, label: t('dock.code') }, sideTabs.value[2]!, ...outTabs.value, sideTabs.value[1]!])

watch(() => [files.epoch, files.project.from], () => { prefs.scene = !!examples.find(e => files.project.from === 'example:' + e.id)?.first?.live && 'gpu' in navigator }, { immediate: true, flush: 'sync' })
watch(() => run.error, (e) => e && (out.value = 'problems'))
watch(() => run.spot, (s) => s?.focus && (page.value = 'code'))

async function picture() {
  const blob = await stage.value?.picture()
  if (blob) save(`${files.project.name}.png`, blob, 'image/png')
}

async function reset() {
  const from = files.project.from?.startsWith('example:') ? files.project.from.slice(8) : ''
  if (!from || !(await door.example(from))) showExamples.value = true
}

function chosen(e: Event) {
  const el = e.target as HTMLInputElement
  if (el.files?.length) door.bring([...el.files])
  el.value = ''
}

function dropped(e: DragEvent) {
  dragging.value = false
  const list = [...(e.dataTransfer?.files ?? [])]
  if (list.length) door.bring(list)
}

function saveNow() {
  files.save().then(() => toast.add({ title: t(files.saveFailed ? 'play.saveFailed' : 'play.saved'), id: 'saved' }))
}

function openTools() {
  if (wide.value) side.value = 'tools'
  else page.value = 'tools'
}

const keys: Record<string, () => void> = {
  'mod+enter': () => run.start(),
  'mod+.': () => run.stop(),
  'mod+s': saveNow,
  'mod+b': () => (prefs.saved.side = !prefs.saved.side),
  'alt+KeyT': openTools,
  'alt+KeyE': () => (showExamples.value = !showExamples.value),
  'alt+Digit1': () => stage.value?.look('home'),
  'alt+Digit2': () => stage.value?.look('front'),
  'alt+Digit3': () => stage.value?.look('side'),
  'alt+Digit4': () => stage.value?.look('top'),
  'alt+KeyF': () => stage.value?.focus(),
}

function press(e: KeyboardEvent) {
  if (e.defaultPrevented) return
  const mod = e.ctrlKey || e.metaKey
  const act = mod && !e.altKey ? keys[`mod+${e.key.toLowerCase()}`] : e.altKey && !mod ? keys[`alt+${e.code}`] : undefined
  if (!act) return
  e.preventDefault()
  act()
}

function focusIn(e: FocusEvent) {
  typing.value = !wide.value && page.value === 'code' && !!(e.target as HTMLElement).closest('.cm-editor')
}

function fit() {
  tall.value = wide.value || !visualViewport ? '' : `${Math.round(visualViewport.height)}px`
  if (tall.value) scrollTo(0, 0)
}

function leave() {
  files.flush()
}

watch(() => files.active, () => !wide.value && (prefs.saved.side = false))

onMounted(() => {
  if (!wide.value) prefs.saved.side = false
  const lesson = takeLesson(location.search)
  run.boot(locale.value, lesson?.runtime).then(() => door.arrive(lesson)).finally(() => { arrived.value = true })
  addEventListener('keydown', press)
  visualViewport?.addEventListener('resize', fit)
  addEventListener('hashchange', door.again)
  addEventListener('pagehide', leave)
  document.addEventListener('visibilitychange', leave)
})
onBeforeUnmount(() => {
  removeEventListener('keydown', press)
  visualViewport?.removeEventListener('resize', fit)
  removeEventListener('hashchange', door.again)
  removeEventListener('pagehide', leave)
  document.removeEventListener('visibilitychange', leave)
  leave()
  run.shutdown()
})
</script>

<template>
  <div class="fixed inset-x-0 top-0 flex h-dvh flex-col overflow-hidden" :style="tall ? { height: tall } : undefined" @dragover.prevent="dragging = true" @dragleave.self="dragging = false" @drop.prevent="dropped">
    <PlayBar @projects="showProjects = true" @examples="showExamples = true" @share="showShare = true" @keys="showKeys = true" @import="picker?.click()" @reset="reset" @picture="picture" />
    <h1 class="sr-only">{{ t('play.title') }}</h1>

    <div v-if="wide" class="flex min-h-0 flex-1">
      <div class="flex min-w-0 flex-col" :style="{ width: `${prefs.saved.split}%` }">
        <div class="flex min-h-0 flex-1">
          <PlayFiles v-if="prefs.saved.side" class="w-44 shrink-0 border-e border-default" />
          <div class="flex min-w-0 flex-1 flex-col">
            <PlayTabs />
            <PlayEditor class="min-h-0 flex-1" />
          </div>
        </div>
        <PlaySplit v-model="prefs.saved.dockSize" axis="y" from="end" :min="12" :max="70" :label="t('dock.resize')" />
        <PlayDock v-model="out" :tabs="outTabs" class="shrink-0" :style="{ height: `${prefs.saved.dockSize}%` }">
          <PlayProblems v-if="out === 'problems'" />
          <PlayConsole v-else />
        </PlayDock>
      </div>
      <PlaySplit v-model="prefs.saved.split" axis="x" :min="25" :max="72" :label="t('dock.resize')" />
      <div class="flex min-w-0 flex-1 flex-col">
        <PlayWorld v-if="arrived && worldly" ref="stage" class="min-h-0 flex-1" />
        <PlayLive v-else-if="run.villa || (arrived && prefs.live)" :key="String(run.villa)" ref="stage" class="min-h-0 flex-1" @examples="showExamples = true" @leave="prefs.live = false" />
        <PlayStage v-else-if="arrived" ref="stage" class="min-h-0 flex-1" />
        <PlaySplit v-model="prefs.saved.dockSize" axis="y" from="end" :min="12" :max="70" :label="t('dock.resize')" />
        <PlayDock v-model="side" :tabs="sideTabs" class="shrink-0" :style="{ height: `${prefs.saved.dockSize}%` }">
          <PlayParams v-if="side === 'params'" />
          <PlayTools v-else-if="side === 'tools'" v-model="tool" />
          <PlayParts v-else />
        </PlayDock>
      </div>
    </div>

    <div v-else class="flex min-h-0 flex-1 flex-col" @focusin="focusIn" @focusout="typing = false">
      <PlayWorld v-if="arrived && worldly" v-show="!typing" ref="stage" class="min-h-0 shrink-0" :style="{ height: `${100 - prefs.saved.phone}%` }" />
      <PlayLive v-else-if="run.villa || (arrived && prefs.live)" v-show="!typing" :key="String(run.villa)" ref="stage" class="min-h-0 shrink-0" :style="{ height: `${100 - prefs.saved.phone}%` }" @examples="showExamples = true" @leave="prefs.live = false" />
      <PlayStage v-else-if="arrived" v-show="!typing" ref="stage" class="min-h-0 shrink-0" :style="{ height: `${100 - prefs.saved.phone}%` }" />
      <PlaySplit v-show="!typing" v-model="prefs.saved.phone" axis="y" from="end" :min="20" :max="80" :label="t('dock.resize')" />
      <PlayDock v-model="page" :tabs="pageTabs" class="min-h-0 flex-1">
        <PlayParams v-if="page === 'params'" />
        <div v-else-if="page === 'code'" class="flex h-full flex-col">
          <PlayTabs />
          <div class="relative min-h-0 flex-1">
            <PlayEditor class="h-full" />
            <PlayFiles v-if="prefs.saved.side" class="absolute inset-y-0 start-0 w-56 border-e border-default" />
          </div>
        </div>
        <PlayProblems v-else-if="page === 'problems'" />
        <PlayConsole v-else-if="page === 'console'" />
        <PlayTools v-else-if="page === 'tools'" v-model="tool" />
        <PlayParts v-else />
      </PlayDock>
    </div>

    <PlayProjects v-model:open="showProjects" @created="page = 'code'" @import="picker?.click()" />
    <PlayExamples v-model:open="showExamples" />
    <PlayShare v-model:open="showShare" />
    <PlayKeys v-model:open="showKeys" />
    <input ref="picker" type="file" multiple accept=".zip,.js,.mjs,.ts,.json,.ply,.splat" class="hidden" @change="chosen">
    <div v-if="dragging" class="pointer-events-none absolute inset-2 z-50 grid place-items-center border-2 border-inverted bg-default/85 text-lg font-semibold text-highlighted">{{ t('door.drop') }}</div>
  </div>
</template>
