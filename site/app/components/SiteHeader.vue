<script setup lang="ts">
import { brand } from '~/brand'

const { t } = useI18n()
const localePath = useLocalePath()
const route = useRoute()
const search = useState('search-open', () => false)
const links = computed(() => [
  { to: localePath('/playground'), label: t('nav.playground') },
  { to: localePath('/docs'), label: t('nav.docs') },
  { to: localePath('/parts'), label: t('nav.parts') },
  { to: localePath('/showcase'), label: t('nav.showcase') },
  { to: localePath('/') + '#install', label: t('home.install.link') },
])
</script>

<template>
  <header class="z-30 border-b border-default bg-default md:sticky md:top-0">
    <a href="#main" class="sr-only focus:not-sr-only focus:absolute focus:z-50 focus:bg-inverted focus:px-3 focus:py-2 focus:text-inverted">{{ t('nav.skip') }}</a>
    <div class="page flex min-h-(--ui-header-height) flex-wrap items-center gap-x-4 lg:gap-x-8">
      <NuxtLink :to="localePath('/')" class="wide py-2 text-[1.35rem] font-bold text-highlighted"><img src="/mark.svg" width="30" height="30" alt="" class="me-2 inline-block align-middle" />{{ brand.name }}</NuxtLink>
      <nav :aria-label="t('nav.main')" class="order-last -mx-2 flex basis-full flex-wrap md:order-none md:basis-auto">
        <NuxtLink v-for="l in links" :key="l.to" :to="l.to" class="flex min-h-10 items-center rounded-lg px-1 text-[0.81rem] min-[370px]:px-1.5 min-[370px]:text-sm md:px-3 md:text-[0.9375rem] text-muted hover:text-highlighted" :class="route.path.startsWith(l.to) && 'bg-elevated font-semibold text-highlighted!'">{{ l.label }}</NuxtLink>
        <a :href="brand.repo" class="flex min-h-10 items-center gap-2 rounded-lg px-1 text-muted hover:text-highlighted min-[370px]:px-1.5 md:px-3 md:text-[0.9375rem]" :aria-label="t('nav.github')"><GithubMark class="size-[1.15rem]" /><span class="hidden lg:inline">{{ t('nav.github') }}</span></a>
      </nav>
      <div class="ms-auto flex items-center gap-1">
        <UButton class="rounded-lg bg-muted" icon="i-lucide-search" size="md" :aria-label="t('search.open')" @click="search = true">
          <span class="hidden text-muted lg:inline">{{ t('search.open') }}</span>
        </UButton>
        <VersionSwitch />
        <LocaleSwitch />
        <ThemeButton size="md" />
      </div>
    </div>
    <DocSearch />
  </header>
</template>
