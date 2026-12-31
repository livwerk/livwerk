<script setup lang="ts">
import type { NuxtError } from '#app'

const props = defineProps<{ error: NuxtError }>()
const { t, locale } = useI18n()
const localePath = useLocalePath()
const missing = computed(() => props.error.status === 404)
useHead({ htmlAttrs: { lang: locale }, title: () => t(missing.value ? 'notFound.title' : 'broken.title') })
</script>

<template>
  <UApp>
    <NuxtLayout name="default">
      <NotFound v-if="missing" />
      <section v-else class="page py-24">
        <h1 class="wide text-4xl font-semibold text-highlighted">{{ t('broken.title') }}</h1>
        <p class="mt-4 max-w-prose text-muted">{{ error.message }}</p>
        <UButton class="mt-8" variant="solid" size="lg" @click="clearError({ redirect: localePath('/') })">{{ t('notFound.home') }}</UButton>
      </section>
    </NuxtLayout>
  </UApp>
</template>
