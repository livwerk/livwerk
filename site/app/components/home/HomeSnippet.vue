<script setup lang="ts">
import { paintLines } from '~/lib/source/paint'

const props = defineProps<{ code: string; file?: string }>()
const lines = computed(() => paintLines(props.code))
</script>

<template>
  <figure class="code">
    <figcaption v-if="file" class="code-bar"><span class="name">{{ file }}</span></figcaption>
    <pre class="shiki" tabindex="0"><code><span v-for="(line, i) in lines" :key="i" class="block min-h-[1.65em]"><span v-for="(b, j) in line" :key="j" :class="b.knob && 'knob px-px'" :style="b.look ? { color: `var(--code-token-${b.look})` } : undefined">{{ b.text }}</span></span></code></pre>
  </figure>
</template>
