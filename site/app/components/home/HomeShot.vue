<script setup lang="ts">
defineProps<{ name: string; width: number; height: number; alt: string }>()
</script>

<template>
  <div class="bg-elevated">
    <img v-for="m in ['light', 'dark']" :key="m" :src="`/home/${name}-${m}.webp`" :width="width" :height="height" :alt="alt" loading="lazy" decoding="async" class="h-auto w-full max-sm:min-h-52 max-sm:object-cover" :class="m === 'light' ? 'dark:hidden' : 'hidden dark:block'">
  </div>
</template>
