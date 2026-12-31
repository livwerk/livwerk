<script setup lang="ts">
const { t } = useI18n()
const localePath = useLocalePath()
const links = [
  { key: 'read', page: 'parameters', icon: 'i-lucide-sliders-horizontal' },
  { key: 'check', page: 'checking', icon: 'i-lucide-scan-line' },
  { key: 'glb', page: 'packages', icon: 'i-lucide-package-open' },
]
</script>

<template>
  <section class="page py-14 md:py-20">
    <div class="flex flex-wrap items-center justify-between gap-3">
      <h2 class="eyebrow text-muted">{{ t('home.work.title') }}</h2>
      <p class="text-sm text-muted">{{ t('nav.unstable') }}</p>
    </div>
    <div class="mt-5 grid gap-8 border-t border-accented pt-6 md:grid-cols-3 lg:gap-16">
      <article v-for="item in links" :key="item.key">
        <h3>
          <NuxtLink :to="localePath('/docs/' + item.page)" class="group flex items-center gap-3 text-xl font-semibold tracking-tight text-highlighted lg:text-2xl">
            <UIcon :name="item.icon" class="size-5 shrink-0" />{{ t('home.work.' + item.key + '.title') }}
            <UIcon name="i-lucide-arrow-up-right" class="size-4 shrink-0 text-muted group-hover:text-highlighted" />
          </NuxtLink>
        </h3>
        <p class="mt-3 max-w-[46ch] leading-relaxed text-toned">{{ t('home.work.' + item.key + '.body') }}</p>
      </article>
    </div>
  </section>
</template>
