<script setup lang="ts">
import { effectScope } from 'vue'
import type { Mirror } from '~/lib/editor/mirror'
import { kitWords } from '~/lib/source/kit'
import { useProject } from '~/stores/project'
import { usePrefs } from '~/stores/prefs'
import { useRun } from '~/stores/run'

const files = useProject()
const run = useRun()
const prefs = usePrefs()
const { t } = useI18n()
const { marks } = useMarks()
const host = ref<HTMLElement>()
let mirror: Mirror | undefined
let shown = ''

function edit(text: string) {
  if (files.project.files[shown] === undefined || files.project.files[shown] === text) return
  files.write(shown, text)
  if (prefs.saved.auto) run.soon(600)
  else run.stale = true
}

function show() {
  if (!mirror) return
  shown = ''
  mirror.open(files.project.files[files.active] ?? '', /\.m?[jt]s$/.test(files.active))
  shown = files.active
  pin()
}

const pin = () => mirror?.marks(marks.value.filter((m) => m.file === shown))

function jump() {
  if (run.spot && run.spot.file === shown) mirror?.jump(run.spot.line, false)
}

const bindings = effectScope()

onMounted(async () => {
  const { makeMirror } = await import('~/lib/editor/mirror')
  if (!host.value) return
  mirror = makeMirror(host.value, t('editor.label'), edit, () => run.start())
  show()
  jump()
  bindings.run(() => {
    watch(() => run.types, (l) => mirror!.words(kitWords(l)), { immediate: true })
    watch(() => [files.active, files.epoch], show, { flush: 'post' })
    watch(() => files.project.files[files.active], (text) => text !== undefined && shown === files.active && mirror!.sync(text))
    watch(marks, pin)
    watch(() => run.spot, () => nextTick(jump))
  })
})

onBeforeUnmount(() => mirror?.view.destroy())
</script>

<template>
  <div ref="host" class="h-full min-h-0 overflow-hidden bg-(--sheet) text-[0.875rem]" />
</template>
