<script setup lang="ts">
import type { Row } from '~/lib/home/rows'

defineProps<{ file: string; rows: Row[] }>()
const emit = defineEmits<{ set: [value: number]; over: [id: string] }>()
</script>

<template>
  <div class="overflow-hidden rounded-lg border border-white/12 bg-black/55 backdrop-blur-md">
    <p class="border-b border-white/10 px-4 py-2 font-mono text-xs text-white/60">{{ file }}</p>
    <pre class="dark scroll-thin overflow-x-auto py-3 font-mono text-[0.78rem] leading-[1.75]" tabindex="0"><code class="block w-max min-w-full"><template v-for="(row, i) in rows" :key="i"><component
      :is="row.id ? 'button' : 'span'" class="row" :class="[row.state, row.id && 'pick']" :type="row.id && 'button'" @pointerenter="row.id && emit('over', row.id)" @pointerleave="row.id && emit('over', '')" @focus="row.id && emit('over', row.id)" @blur="row.id && emit('over', '')" @click="row.id && emit('over', row.id)"
    ><template v-for="(b, j) in row.bits" :key="j"><HomeKnob v-if="row.dial?.at === j" :name="row.dial.param.name" :value="row.dial.value" :param="row.dial.param" @set="(v) => emit('set', Number(v))" /><span v-else :style="b.look && row.state !== 'broken' ? { color: `var(--code-token-${b.look})` } : undefined">{{ b.text }}</span></template></component><span v-if="row.note" class="note" :class="row.state">{{ row.note }}</span></template></code></pre>
  </div>
</template>

<style scoped>
.row { display: block; width: 100%; padding-inline: 1rem; text-align: start; border-inline-start: 2px solid transparent; transition: opacity 0.35s, background 0.35s, border-color 0.35s; }
.pick { cursor: pointer; padding-block: 0.3rem; }
.still { opacity: 0.32; }
.lit { border-color: var(--mark); background: rgb(228 237 78 / 0.1); }
.added { border-color: #7ddf9a; background: rgb(125 223 154 / 0.13); }
.broken { border-color: var(--mark); background: rgb(228 237 78 / 0.13); color: var(--mark); text-decoration: line-through; text-decoration-thickness: 1px; }
.note { display: block; padding-inline: 1rem; border-inline-start: 2px solid transparent; font-family: var(--font-sans); font-size: 0.8rem; color: rgb(255 255 255 / 0.66); }
.note.lit { border-color: var(--mark); color: var(--mark); }
.note.added { border-color: #7ddf9a; color: #a4ecb9; }
</style>
