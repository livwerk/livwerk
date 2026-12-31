<script setup lang="ts">
const props = withDefaults(defineProps<{ axis: 'x' | 'y'; min?: number; max?: number; from?: 'start' | 'end'; label: string }>(), { min: 15, max: 85, from: 'start' })
const size = defineModel<number>({ required: true })
const held = ref(false)
const bar = ref<HTMLElement>()

const clamp = (v: number) => Math.min(props.max, Math.max(props.min, v))

function move(e: PointerEvent) {
  if (!held.value || !bar.value) return
  const r = bar.value.parentElement!.getBoundingClientRect()
  const k = props.axis === 'x' ? (e.clientX - r.left) / r.width : (e.clientY - r.top) / r.height
  size.value = clamp((props.from === 'end' ? 1 - k : k) * 100)
}

function key(e: KeyboardEvent) {
  const back = props.axis === 'x' ? 'ArrowLeft' : 'ArrowUp'
  const on = props.axis === 'x' ? 'ArrowRight' : 'ArrowDown'
  if (e.key !== back && e.key !== on) return
  e.preventDefault()
  size.value = clamp(size.value + (e.key === on ? 2 : -2) * (props.from === 'end' ? -1 : 1))
}

function grab(e: PointerEvent) {
  held.value = true
  bar.value?.setPointerCapture(e.pointerId)
}
</script>

<template>
  <div ref="bar" role="separator" tabindex="0" :aria-label="label" :aria-orientation="axis === 'x' ? 'vertical' : 'horizontal'" :aria-valuenow="Math.round(size)" :aria-valuemin="min" :aria-valuemax="max" class="group relative z-10 shrink-0 touch-none bg-border select-none" :class="axis === 'x' ? 'w-px cursor-col-resize' : 'h-px cursor-row-resize'" @pointerdown.prevent="grab" @pointermove="move" @pointerup="held = false" @pointercancel="held = false" @keydown="key">
    <span class="absolute transition-colors group-hover:bg-inverted group-focus-visible:bg-inverted" :class="[axis === 'x' ? '-inset-x-px inset-y-0' : 'inset-x-0 -inset-y-px', held && 'bg-inverted']" />
    <span class="absolute" :class="axis === 'x' ? '-inset-x-1.5 inset-y-0' : 'inset-x-0 -inset-y-2'" />
  </div>
</template>
