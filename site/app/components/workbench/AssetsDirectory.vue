<script setup lang="ts">
import type { Release } from '~/lib/market/card'
import { directory, type Part } from '~/lib/parts/directory'
import { release } from '~/lib/parts/project'

const props = defineProps<{ words: string[] }>()
const emit = defineEmits<{ select: [item: Release]; fail: [error: unknown] }>()
const { t } = useI18n()
const parts = shallowRef<Part[]>(), busy = ref('')
const found = computed(() => (parts.value ?? []).filter((p) => {
  const text = [p.spec, p.title, p.card.provide, ...Object.keys(p.card.params ?? {})].join(' ').toLowerCase()
  return props.words.every((w) => text.includes(w))
}))
async function open() {
  try { parts.value = await directory() } catch (e) { emit('fail', e) }
}
async function choose(part: Part) {
  busy.value = part.spec
  try { emit('select', await release(part)) } catch (e) { emit('fail', e) }
  busy.value = ''
}
onMounted(open)
</script>

<template>
  <div class="grid grid-cols-2 gap-2">
    <button v-for="p in found" :key="p.spec" type="button" :disabled="!!busy" class="min-w-0 cursor-pointer rounded-lg border border-default p-1.5 text-start hover:bg-elevated disabled:cursor-wait" @click="choose(p)">
      <PartsPartImage :part="p" class="rounded-md" />
      <strong class="mt-1.5 block truncate text-highlighted">{{ p.title }}</strong>
      <span class="figure block truncate text-muted">{{ busy === p.spec ? t('parts.loading') : p.spec }}</span>
    </button>
    <p v-if="!found.length" class="col-span-2 text-muted">{{ t(parts ? 'parts.none' : 'parts.loading') }}</p>
  </div>
</template>
