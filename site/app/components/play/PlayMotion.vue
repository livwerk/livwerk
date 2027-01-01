<script setup lang="ts">
import { sceneStage } from '~/lib/viewer/active'

const playing = defineModel<boolean>({ required: true })
const { t } = useI18n()
const now = ref(0)
const secs = ref(0)
let frame = 0
function follow() {
  frame = requestAnimationFrame(follow)
  const m = sceneStage.value?.moment
  if (!m) return
  now.value = m.time
  secs.value = m.secs
}
function seek(e: Event) {
  playing.value = false
  sceneStage.value?.seek(Number((e.target as HTMLInputElement).value))
}
onMounted(follow)
onBeforeUnmount(() => cancelAnimationFrame(frame))
</script>

<template>
  <div class="flex items-center gap-1 pe-2">
    <UTooltip :text="t(playing ? 'stage.pause' : 'stage.play')">
      <UButton :icon="playing ? 'i-lucide-pause' : 'i-lucide-play'" :aria-label="t(playing ? 'stage.pause' : 'stage.play')" @click="playing = !playing" />
    </UTooltip>
    <input type="range" min="0" :max="secs" step="0.01" :value="now" :aria-label="t('stage.moment')" class="h-1 w-20 cursor-pointer accent-(--mark) sm:w-36" @input="seek">
    <span class="figure w-9 text-end text-xs text-toned">{{ now.toFixed(1) }} s</span>
  </div>
</template>
