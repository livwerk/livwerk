<script setup lang="ts">
import type { Showcase } from '~/lib/showcase'

const props = defineProps<{ project: Showcase; number?: number }>()
const { t } = useI18n()
const localePath = useLocalePath()
const textOf = useLocaleText()
const copy = computed(() => textOf(props.project.text))
const at = ref(-1)
</script>

<template>
  <article
    :id="project.id" class="grid scroll-mt-20 gap-6"
    :class="number
      ? ['lg:gap-16', number % 2 ? 'lg:grid-cols-[2fr_1fr]' : 'lg:grid-cols-[1fr_2fr]']
      : 'items-start border-t border-default py-8 sm:grid-cols-[1fr_2fr] lg:grid-cols-[1fr_2fr_0.8fr] lg:gap-10'"
  >
    <ShowcaseImage
      :shot="project.shots[0]!" :priority="number === 1" class="self-start"
      :class="!!number && number % 2 === 0 && 'lg:order-last'" @click="at = 0"
    />
    <div :class="!!number && 'flex flex-col'">
      <p v-if="number" class="eyebrow mb-4 flex items-center gap-3 text-muted">
        <span class="marked px-1.5 py-0.5">{{ String(number).padStart(2, '0') }}</span>
        {{ t(`showcase.field.${project.id}`) }}
      </p>
      <h2 class="font-semibold tracking-tight text-highlighted" :class="number ? 'text-3xl sm:text-4xl xl:text-5xl' : 'text-2xl'">{{ copy.title }}</h2>
      <p class="mt-3 max-w-prose text-pretty text-toned" :class="!!number && 'sm:text-lg'">{{ copy.blurb }}</p>
      <NuxtLink
        v-if="project.source?.example" :to="localePath({ path: '/playground', query: { example: project.source.example } })"
        class="mt-4 inline-flex min-h-10 items-center gap-2 self-start text-sm font-semibold text-highlighted underline decoration-(--ui-border-accented) underline-offset-4 hover:decoration-current"
      >
        {{ t('showcase.open') }}<UIcon name="i-lucide-arrow-up-right" class="size-4" />
      </NuxtLink>
      <p v-if="project.id === 'villa'" class="max-w-prose text-sm text-muted">{{ copy.note }}</p>
      <details v-if="copy.note || project.facts?.length" class="group/notes mt-2 max-w-prose text-sm text-muted">
        <summary class="flex w-fit cursor-pointer list-none items-center gap-2 py-2 hover:text-highlighted [&::-webkit-details-marker]:hidden">
          {{ t('showcase.notes') }}<UIcon name="i-lucide-plus" class="size-4 group-open/notes:rotate-45" />
        </summary>
        <p v-if="copy.note && project.id !== 'villa'">{{ copy.note }}</p>
        <dl v-if="project.facts?.length" class="mt-2">
          <div v-for="(fact, i) in project.facts" :key="i" class="flex justify-between gap-4 border-t border-default py-2">
            <dt class="first-letter:uppercase">{{ textOf(fact.text).label }}</dt>
            <dd class="figure text-end text-highlighted">{{ fact.value }}</dd>
          </div>
        </dl>
      </details>
      <div v-if="number && project.shots.length > 1" class="mt-auto grid max-w-lg gap-3 pt-6" :class="project.shots.length === 5 ? 'grid-cols-4' : 'grid-cols-2'">
        <figure v-for="(shot, i) in project.shots.slice(1)" :key="shot.src">
          <ShowcaseImage :shot="shot" @click="at = i + 1" />
          <figcaption v-if="project.shots.length <= 3" class="mt-2 text-sm text-muted">{{ textOf(shot.text).title }}</figcaption>
        </figure>
      </div>
    </div>
    <div v-if="!number && project.shots.length > 1" class="grid max-w-xs grid-cols-2 gap-3 sm:col-start-2 lg:col-start-3">
      <ShowcaseImage v-for="(shot, i) in project.shots.slice(1)" :key="shot.src" :shot="shot" @click="at = i + 1" />
    </div>
    <ShotView v-model="at" :shots="project.shots" />
  </article>
</template>
