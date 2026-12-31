<script setup lang="ts">
import { uiLocales } from '#build/ui-locales.mjs'
import { brand } from '~/brand'

const { locale } = useI18n()
const head = useLocaleHead({ seo: true })

useHead(() => ({
  htmlAttrs: head.value.htmlAttrs,
  link: head.value.link,
  meta: head.value.meta,
  titleTemplate: (t?: string) => (t ? `${t} · ${brand.titleSuffix}` : brand.name),
}))
</script>

<template>
  <UApp :locale="uiLocales[locale]" :tooltip="{ delayDuration: 350 }">
    <NuxtLayout>
      <NuxtPage />
    </NuxtLayout>
  </UApp>
</template>
