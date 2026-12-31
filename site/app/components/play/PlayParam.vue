<script setup lang="ts">
import type { ForgeParam, ForgeVar } from '~/forge/types'
import { controlOf, initial, longHex, stepOf } from '~/lib/params'

const props = defineProps<{ param: ForgeParam; value: ForgeVar }>()
const emit = defineEmits<{ set: [value: ForgeVar]; reset: []; find: [] }>()
const { t } = useI18n()
const id = useId()
const kind = computed(() => controlOf(props.param))
const step = computed(() => stepOf(props.param))
const changed = computed(() => props.value !== initial(props.param))
const fill = computed(() => {
  const { min = 0, max = 1 } = props.param
  return `${(Math.min(1, Math.max(0, (Number(props.value) - min) / (max - min || 1))) * 100).toFixed(2)}%`
})
const tidy = (n: number) => Number(n.toFixed(Math.max(0, Math.min(8, Math.ceil(-Math.log10(step.value)) + 1))))
const label = computed(() => props.param.note || props.param.name)

function typed(e: Event) {
  const n = Number((e.target as HTMLInputElement).value)
  if (Number.isFinite(n)) emit('set', n)
}
</script>

<template>
  <div class="grid min-h-13 grid-cols-[minmax(0,1fr)_auto] items-center gap-x-3 gap-y-0.5 rounded-lg border border-default bg-(--sheet) px-3 py-2">
    <label :for="id" class="truncate text-[0.8125rem] font-medium text-toned" :title="param.note ? `${param.name} — ${param.note}` : param.name">{{ label }}</label>
    <div class="flex h-7 items-center gap-1">
      <button v-if="changed" type="button" class="grid size-6 cursor-pointer place-items-center rounded-xs text-dimmed hover:bg-elevated hover:text-highlighted" :aria-label="t('params.resetOne', { name: param.name })" @click="emit('reset')">
        <UIcon name="i-lucide-rotate-ccw" class="size-3.5" />
      </button>
      <template v-if="kind === 'range' || kind === 'number'">
        <input type="number" :value="tidy(Number(value))" :min="param.min" :max="param.max" :step="step" class="figure h-6 max-w-24 min-w-8 rounded-xs px-1 text-end field-sizing-content text-[0.8125rem] outline-none [appearance:textfield] focus:bg-(--sheet) focus:text-highlighted" :class="changed ? 'marked' : 'text-highlighted'" :aria-label="label" @change="typed">
        <span v-if="param.unit" class="min-w-4 text-xs text-dimmed">{{ param.unit }}</span>
      </template>
      <USwitch v-else-if="kind === 'switch'" :id="id" :model-value="!!value" size="sm" @update:model-value="(v: boolean) => emit('set', v)" />
      <span v-else-if="kind === 'color'" class="flex items-center gap-1.5">
        <span class="figure text-[0.8125rem]" :class="changed && 'marked px-1'">{{ value }}</span>
        <input :id="id" type="color" :value="longHex(value)" class="h-6 w-9 cursor-pointer appearance-none border border-accented bg-transparent p-0" @input="emit('set', ($event.target as HTMLInputElement).value)" @change="emit('set', ($event.target as HTMLInputElement).value)">
      </span>
    </div>
    <input v-if="kind === 'range'" :id="id" type="range" class="slider col-span-2" :style="{ '--fill': fill }" :min="param.min" :max="param.max" :step="step" :value="Number(value)" @input="emit('set', tidy(Number(($event.target as HTMLInputElement).value)))" @change="emit('set', tidy(Number(($event.target as HTMLInputElement).value)))">
    <USelect v-else-if="kind === 'choice'" :id="id" :model-value="(value as string)" :items="(param.of as string[])" size="sm" class="col-span-2 w-full" @update:model-value="(v: any) => emit('set', v)" />
    <input v-else-if="kind === 'text'" :id="id" type="text" :value="String(value)" class="col-span-2 h-7 w-full rounded-xs border border-default bg-(--sheet) px-2 text-[0.8125rem]" @change="emit('set', ($event.target as HTMLInputElement).value)">
  </div>
</template>
