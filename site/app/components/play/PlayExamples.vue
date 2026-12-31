<script setup lang="ts">
import { examples } from '~/lib/examples'
import { useProject } from '~/stores/project'

const open = defineModel<boolean>('open', { required: true })
const { t, te } = useI18n()
const f = useFormat()
const files = useProject()
const door = useDoor()
const textOf = useLocaleText()
const tag = ref('')
const tags = computed(() => [...new Set(examples.flatMap((e) => e.tags))])
const list = computed(() => examples.filter((e) => !tag.value || e.tags.includes(tag.value)))
const nameOf = (k: string) => (te(`tag.${k}`) ? t(`tag.${k}`) : k)

function pick(id: string) {
  open.value = false
  door.example(id)
}
</script>

<template>
  <USlideover v-model:open="open" :title="t('examples.title')" :description="t('examples.hint')" side="left" :ui="{ content: 'max-w-4xl!', body: 'p-4 sm:p-5' }">
    <template #body>
      <div v-if="tags.length > 1" class="mb-4 flex flex-wrap gap-1">
        <UButton v-for="k in ['', ...tags]" :key="k" :variant="tag === k ? 'solid' : 'ghost'" :aria-pressed="tag === k" @click="tag = k">{{ k ? nameOf(k) : t('examples.all') }}</UButton>
      </div>
      <ul class="grid grid-cols-[repeat(auto-fill,minmax(min(100%,13rem),1fr))] gap-x-4 gap-y-6">
        <li v-for="e in list" :key="e.id">
          <button type="button" class="group block w-full cursor-pointer text-start" @click="pick(e.id)">
            <span class="block aspect-3/2 overflow-hidden rounded-lg bg-elevated">
              <img v-if="e.cover" :src="e.cover" alt="" loading="lazy" decoding="async" class="size-full object-cover transition-transform duration-300 group-hover:scale-[1.03]">
            </span>
            <span class="mt-2 flex items-center justify-between font-semibold text-highlighted">{{ textOf(e.text).title }}<UIcon name="i-lucide-arrow-up-right" class="text-muted" /></span>
            <span class="mt-0.5 block text-sm text-muted">{{ textOf(e.text).blurb }}</span>
          </button>
        </li>
      </ul>
      <section v-if="files.shelf.length" class="mt-10 border-t border-default pt-5">
        <h3 class="text-sm font-semibold text-highlighted">{{ t('examples.shelf') }}</h3>
        <p class="mt-1 text-sm text-muted">{{ t('examples.shelfHint') }}</p>
        <ul class="mt-3">
          <li v-for="k in files.shelf" :key="k.at">
            <button type="button" class="flex w-full cursor-pointer items-baseline gap-3 px-2 py-1.5 text-start text-sm hover:bg-elevated" @click="open = false; door.back(k)">
              <span class="figure min-w-0 flex-1 truncate text-highlighted">{{ k.name }}</span>
              <span class="text-muted">{{ t('examples.files', { n: Object.keys(k.files).length }, Object.keys(k.files).length) }}</span>
              <time class="text-muted">{{ f.when(k.at) }}</time>
            </button>
          </li>
        </ul>
      </section>
    </template>
  </USlideover>
</template>
