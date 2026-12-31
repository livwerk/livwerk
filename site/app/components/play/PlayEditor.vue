<script setup lang="ts">
import { useMediaQuery } from '@vueuse/core'
import { usePrefs } from '~/stores/prefs'

const prefs = usePrefs()
const touch = useMediaQuery('(pointer: coarse) and (hover: none)')
const PlayMonaco = defineAsyncComponent(() => import('./PlayMonaco.vue'))
const PlayMirror = defineAsyncComponent(() => import('./PlayMirror.vue'))
</script>

<template>
  <PlayMirror v-if="touch || prefs.saved.simpleEditor" />
  <PlayMonaco v-else />
</template>
