<script setup lang="ts">
import { examples } from '~/lib/examples'
import { useProject } from '~/stores/project'
import { useRun } from '~/stores/run'

const { t } = useI18n()
const f = useFormat()
const run = useRun()
const files = useProject()
const cover = computed(() => examples.find((e) => files.project.from === 'example:' + e.id)?.cover)
const spent = useElapsed()
const pct = computed(() => (run.status.stage === 'download' ? (run.status.progress ?? 0) : 1))
</script>

<template>
  <div class="grid place-items-center p-6">
    <img v-if="cover && (run.booting || run.running)" :src="cover" alt="" class="absolute inset-0 size-full object-contain opacity-70">
    <div v-if="run.status.stage === 'failed'" class="max-w-sm bg-default p-4 text-sm">
      <p class="font-semibold text-error">{{ t('boot.failed') }}</p>
      <p class="mt-1 text-muted">{{ run.status.message }}</p>
    </div>
    <p v-else-if="files.empty && !run.error" class="max-w-xs text-center text-sm text-toned">{{ t('boot.empty') }}</p>
    <div v-else-if="run.progress !== null" class="relative w-64 self-end rounded-xl bg-default/95 p-4 text-sm shadow-sm" role="status">
      <p class="flex justify-between font-medium text-highlighted"><span>{{ t('boot.model') }}</span><span class="figure">{{ f.percent(run.progress) }}</span></p>
      <div class="mt-2 h-1.5 bg-accented"><span class="block h-full bg-inverted" :style="{ width: `${run.progress * 100}%` }" /></div>
    </div>
    <div v-else-if="run.booting" class="relative w-64 self-end rounded-xl bg-default/95 p-4 text-sm shadow-sm" role="status">
      <p class="flex justify-between font-medium text-highlighted">
        <span>{{ t(run.status.stage === 'download' ? 'boot.download' : 'boot.start') }}</span>
        <span v-if="run.status.stage === 'download'" class="figure">{{ f.percent(pct) }}</span>
      </p>
      <div class="mt-2 h-1.5 bg-accented"><span class="block h-full bg-inverted transition-[width]" :style="{ width: `${pct * 100}%` }" /></div>
      <p class="mt-2 text-muted">{{ t('boot.once') }}</p>
    </div>
    <p v-else-if="run.running" class="relative self-end rounded-lg bg-default/95 px-4 py-2 text-sm text-toned" role="status">{{ t('boot.first') }}<span v-if="spent > 1" class="figure ms-2">{{ f.seconds(spent) }}</span></p>
    <p v-else-if="run.error" class="max-w-sm bg-default p-4 text-sm text-muted">{{ t('boot.noModel') }}</p>
    <p v-else-if="run.stale" class="text-sm text-toned">{{ t('boot.idle') }}</p>
  </div>
</template>
