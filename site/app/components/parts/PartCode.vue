<script setup lang="ts">
const props = defineProps<{ code: string; label?: string }>()
const { t } = useI18n()
const copied = ref(false)
async function copy() {
  await navigator.clipboard.writeText(props.code)
  copied.value = true
  setTimeout(() => { copied.value = false }, 1800)
}
</script>

<template>
  <div class="overflow-hidden rounded-sm bg-[#181b1a] text-white dark:bg-[#262b2a]">
    <button type="button" class="float-end m-2 cursor-pointer rounded-sm p-2 hover:bg-white/15" :aria-label="t(copied ? 'docs.copied' : 'docs.copy') + (label ? ': ' + label : '')" @click="copy"><UIcon :name="copied ? 'i-lucide-check' : 'i-lucide-copy'" class="block" /></button>
    <pre class="scroll-thin overflow-auto p-4 text-sm leading-6" tabindex="0"><code>{{ code }}</code></pre>
  </div>
</template>
