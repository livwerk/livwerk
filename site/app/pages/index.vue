<script setup lang="ts">
const { t } = useI18n()
useSeo(() => t('home.title'), () => t('home.lead'))
useHead({ titleTemplate: '%s' })
</script>

<template>
  <div>
    <HomeShowcase />
    <HomeLesson />
    <HomeChecks />
    <HomeExamples />
    <HomePackages />
    <HomeInstall />
  </div>
</template>
