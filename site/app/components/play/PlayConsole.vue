<script setup lang="ts">
import { useRun } from '~/stores/run'

const { t } = useI18n()
const run = useRun()
const box = ref<HTMLElement>()
let stick = true

function scrolled() {
  const el = box.value!
  stick = el.scrollHeight - el.scrollTop - el.clientHeight < 24
}
watch(() => run.logs, () => nextTick(() => stick && box.value?.scrollTo({ top: box.value.scrollHeight })))

const at = (text: string) => text.match(/([^\s()]+\.m?js):(\d+)(?::(\d+))?/)
function jump(text: string) {
  const m = at(text)
  if (m) run.goto(m[1]!.replace(/^\/?(model\/)?/, ''), Number(m[2]), Number(m[3]) || undefined)
}
</script>

<template>
  <div ref="box" class="scroll-thin h-full overflow-auto" @scroll="scrolled">
    <pre v-for="l in run.logs" :key="l.key" class="figure border-b border-muted px-3 py-1 text-xs leading-5 break-words whitespace-pre-wrap" :class="[l.level === 'error' && 'text-error', l.level === 'warn' && 'text-warning', at(l.text) && 'cursor-pointer hover:bg-muted']" @click="jump(l.text)">{{ l.text }}</pre>
    <p v-if="!run.logs.length" class="p-4 text-sm text-muted">{{ t('console.empty') }}</p>
  </div>
</template>
