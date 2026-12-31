<script setup lang="ts">
import type { ForgeParam, ForgeVar } from '~/forge/types'
import { longHex, stepOf } from '~/lib/params'
import { print } from '~/lib/source/scan'

const props = defineProps<{ name: string; value: ForgeVar; param?: ForgeParam }>()
const emit = defineEmits<{ set: [value: ForgeVar, live: boolean] }>()
const { t } = useI18n()
const held = ref(false)
let from = 0
let start = 0
const step = computed(() => (props.param ? stepOf(props.param) : 0.01))
const label = computed(() => props.param?.note || props.name)
const color = computed(() => typeof props.value === 'string' && /^#/.test(props.value))

function fit(raw: number) {
  const { min = -Infinity, max = Infinity } = props.param ?? {}
  const n = Math.round(raw / step.value) * step.value
  return Number(Math.min(max, Math.max(min, n)).toFixed(4))
}
function grab(e: PointerEvent) {
  held.value = true
  from = e.clientX
  start = Number(props.value)
  ;(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId)
}
function move(e: PointerEvent) {
  if (!held.value) return
  const span = props.param?.max !== undefined ? props.param.max - (props.param.min ?? 0) : 1
  const next = fit(start + ((e.clientX - from) / 180) * span)
  if (next !== props.value) emit('set', next, true)
}
function free() {
  if (held.value) emit('set', props.value, false)
  held.value = false
}
function key(e: KeyboardEvent) {
  const by = { ArrowRight: 1, ArrowUp: 1, ArrowLeft: -1, ArrowDown: -1 }[e.key]
  if (!by) return
  e.preventDefault()
  emit('set', fit(Number(props.value) + by * step.value * (e.shiftKey ? 10 : 1)), false)
}
</script>

<template>
  <label v-if="color" class="marked relative cursor-pointer px-px">{{ print(value) }}<input type="color" class="absolute inset-0 size-full cursor-pointer opacity-0" :value="longHex(value)" :aria-label="label" @input="emit('set', ($event.target as HTMLInputElement).value, true)" @change="emit('set', ($event.target as HTMLInputElement).value, false)"></label>
  <span v-else role="slider" tabindex="0" class="marked relative cursor-ew-resize touch-pan-y px-px select-none after:absolute after:-inset-x-1.5 after:-inset-y-1" :class="held && 'outline-2 outline-(--ui-text-highlighted)'" :aria-label="t('home.drag', { name: label })" :aria-valuenow="Number(value)" :aria-valuemin="param?.min" :aria-valuemax="param?.max" @pointerdown.prevent="grab" @pointermove="move" @pointerup="free" @pointercancel="free" @keydown="key">{{ print(value) }}</span>
</template>
