<script setup lang="ts">
const { t } = useI18n()
useSeo(() => t('home.title'), () => t('home.lead'))
useHead({ titleTemplate: '%s' })
</script>

<template>
  <div>
    <HomeShowcase />
    <HomeHero />
    <HomeChecks />
    <HomeExamples />
    <HomePackages />
    <HomeInstall />
  </div>
</template>
