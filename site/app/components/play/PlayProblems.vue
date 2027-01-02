<script setup lang="ts">
import type { ForgeIssue } from '~/forge/types'
import { useRun } from '~/stores/run'

const { t, te } = useI18n()
const run = useRun()
const { issueSpot } = useMarks()

function jump(i: ForgeIssue) {
  if (i.who) run.selected = i.who
  const at = issueSpot(i)
  if (at) run.goto(at.file, at.line)
}
const kind = (i: ForgeIssue) => (i.kind === 'more' ? '' : te(`issue.${i.kind}`) ? t(`issue.${i.kind}`) : i.kind)
const words = (i: ForgeIssue) => i.text ?? [i.who, i.with].filter(Boolean).join(' · ')
</script>

<template>
  <div class="scroll-thin h-full overflow-auto text-[0.8125rem]">
    <button v-if="run.error" type="button" class="block w-full cursor-pointer border-b border-default px-3 py-2.5 text-start hover:bg-muted" @click="run.goto(run.error.file, run.error.line, run.error.column)">
      <span class="flex items-baseline gap-2">
        <UIcon name="i-lucide-circle-x" class="size-3.5 shrink-0 translate-y-0.5 text-error" />
        <span class="min-w-0 flex-1 font-medium break-words whitespace-pre-wrap text-error">{{ run.error.message }}</span>
        <span v-if="run.error.line" class="figure shrink-0 text-xs text-muted">{{ run.error.file }}:{{ run.error.line }}</span>
      </span>
      <span v-if="run.error.hint" class="mt-1.5 block ps-5.5 break-words whitespace-pre-wrap text-toned"><b class="font-semibold text-highlighted">{{ t('problems.fix') }}</b> {{ run.error.hint }}</span>
    </button>
    <button v-for="(i, n) in run.issues" :key="n" type="button" class="flex w-full cursor-pointer items-baseline gap-2 border-b border-muted px-3 py-1.5 text-start hover:bg-muted" @click="jump(i)">
      <UIcon name="i-lucide-triangle-alert" class="size-3.5 shrink-0 translate-y-0.5 text-warning" />
      <span class="min-w-0 flex-1 break-words"><b class="font-semibold text-highlighted">{{ kind(i) }}</b> {{ words(i) }}</span>
      <span v-if="issueSpot(i)" class="figure shrink-0 text-xs text-muted">{{ issueSpot(i)!.file }}:{{ issueSpot(i)!.line }}</span>
    </button>
    <p v-for="(w, n) in run.warnings" :key="`w${n}`" class="flex items-baseline gap-2 border-b border-muted px-3 py-1.5">
      <UIcon name="i-lucide-info" class="size-3.5 shrink-0 translate-y-0.5 text-muted" />
      <span class="min-w-0 break-words whitespace-pre-wrap">{{ w }}</span>
    </p>
    <p v-if="!run.error && !run.issues.length && !run.warnings.length" class="p-4 text-sm text-muted">{{ t(run.checked ? 'problems.none' : 'problems.wait') }}</p>
  </div>
</template>
