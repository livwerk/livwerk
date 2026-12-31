<script setup lang="ts">
import type { Shot } from '~/lib/showcase'

const props = defineProps<{ shots: Shot[] }>()
const at = defineModel<number>({ required: true })
const { t } = useI18n()
const textOf = useLocaleText()
const box = ref<HTMLDialogElement>()
const shot = computed(() => props.shots[at.value])
const step = (by: number) => (at.value = (at.value + by + props.shots.length) % props.shots.length)
let from = 0

watch(at, (n, old) => {
  if (n >= 0 && old < 0) nextTick(() => box.value?.showModal())
})
function lift(e: PointerEvent) {
  const by = e.clientX - from
  if (e.pointerType !== 'mouse' && Math.abs(by) > 60) step(by < 0 ? 1 : -1)
}
</script>

<template>
  <dialog v-if="shot" ref="box" class="m-0 h-dvh max-h-none w-screen max-w-none bg-default text-default backdrop:bg-black/60" :aria-label="textOf(shot.text).title" @close="at = -1" @keydown.left="step(-1)" @keydown.right="step(1)">
    <div class="flex h-full flex-col">
      <div class="flex items-center gap-1 px-3 py-2">
        <p class="min-w-0 flex-1 truncate font-semibold text-highlighted">{{ textOf(shot.text).title }}</p>
        <span class="figure me-2 text-sm text-muted">{{ t('showcase.count', { n: at + 1, total: shots.length }) }}</span>
        <template v-if="shots.length > 1">
          <UButton size="lg" icon="i-lucide-arrow-left" :aria-label="t('showcase.prev')" @click="step(-1)" />
          <UButton size="lg" icon="i-lucide-arrow-right" :aria-label="t('showcase.next')" @click="step(1)" />
        </template>
        <UButton size="lg" icon="i-lucide-x" :aria-label="t('showcase.close')" @click="box?.close()" />
      </div>
      <div class="min-h-0 flex-1 touch-pan-y" @pointerdown="from = $event.clientX" @pointerup="lift">
        <img :key="shot.src" :src="shot.src" :width="shot.w" :height="shot.h" :alt="textOf(shot.text).title ?? ''" class="size-full object-contain" draggable="false">
      </div>
      <p v-if="textOf(shot.text).text" class="mx-auto max-w-prose px-4 py-3 text-sm text-muted">{{ textOf(shot.text).text }}</p>
    </div>
  </dialog>
</template>
