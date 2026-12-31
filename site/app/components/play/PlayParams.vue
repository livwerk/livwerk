<script setup lang="ts">
import type { ForgeParam, ForgeVar } from '~/forge/types'
import { initial } from '~/lib/params'
import { setKnobs } from '~/lib/source/scan'
import { useProject } from '~/stores/project'
import { useRun } from '~/stores/run'

const { t } = useI18n()
const toast = useToast()
const files = useProject()
const run = useRun()
const list = computed(() => run.report?.params ?? [])
const vars = computed(() => files.project.vars)
const valueOf = (p: ForgeParam) => vars.value[p.name] ?? initial(p)
const touched = computed(() => list.value.filter((p) => p.name in vars.value && vars.value[p.name] !== initial(p)))

function set(p: ForgeParam, value: ForgeVar) {
  files.setVar(p.name, value === initial(p) ? undefined : value)
  if (!run.villa || p.name !== 'shot') run.live()
}

function reset(p?: ForgeParam) {
  const old = { ...vars.value }
  if (p) {
    files.setVar(p.name, undefined)
    if (run.villa && p.name === 'shot') return
  }
  else {
    files.project.vars = {}
    toast.add({ title: t('params.resetDone'), actions: [{ label: t('play.undo'), color: 'neutral', variant: 'outline', onClick: () => { files.project.vars = old; run.live() } }] })
  }
  run.live()
}

function bake() {
  const left: Record<string, ForgeVar> = Object.fromEntries(touched.value.map((p) => [p.name, vars.value[p.name]!]))
  const order = [files.project.entry, ...files.paths.filter((p) => p !== files.project.entry && /\.m?js$/.test(p))]
  for (const path of order) {
    if (!Object.keys(left).length) break
    const { text, done } = setKnobs(files.project.files[path]!, left)
    if (!done.size) continue
    files.write(path, text)
    for (const name of done) {
      delete left[name]
      files.setVar(name, undefined)
    }
  }
  const missed = Object.keys(left)
  toast.add(missed.length ? { title: t('params.bakeMissed', { names: missed.join(', ') }), color: 'warning' } : { title: t('params.baked') })
  run.start()
}
</script>

<template>
  <div class="flex h-full min-h-0 flex-col">
    <div v-if="list.length" class="scroll-thin min-h-0 flex-1 overflow-y-auto px-4 py-3">
      <div class="grid grid-cols-[repeat(auto-fill,minmax(min(100%,13rem),1fr))] gap-2 sm:gap-3">
        <PlayParam v-for="p in list" :key="p.name" :param="p" :value="valueOf(p)" @set="(v) => set(p, v)" @reset="reset(p)" />
      </div>
    </div>
    <p v-else class="max-w-prose p-4 text-sm text-muted">{{ t(run.report ? 'params.none' : 'params.wait') }}</p>
    <div v-if="touched.length" class="flex shrink-0 flex-wrap items-center gap-1 border-t border-default px-2 py-1.5">
      <UButton variant="solid" @click="bake">{{ t('params.bake') }}</UButton>
      <UButton @click="reset()">{{ t('params.reset') }}</UButton>
      <span class="ms-auto px-1 text-xs text-muted">{{ t('params.changed', { n: touched.length }, touched.length) }}</span>
    </div>
  </div>
</template>
