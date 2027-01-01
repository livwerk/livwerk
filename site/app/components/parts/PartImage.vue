<script setup lang="ts">
import { picture, type Part } from '~/lib/parts/directory'

const props = defineProps<{ part: Part; eager?: boolean }>()
const urls = computed(() => picture(props.part.view))
const mirror = ref(0)
watch(urls, () => { mirror.value = 0 })
</script>

<template>
  <img :src="urls[mirror]" :alt="part.title" width="720" height="720" :loading="eager ? 'eager' : 'lazy'" decoding="async" class="aspect-square w-full bg-elevated object-cover" @error="mirror = Math.min(mirror + 1, urls.length - 1)">
</template>
