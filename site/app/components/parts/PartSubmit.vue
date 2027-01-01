<script setup lang="ts">
import type { Part } from '~/lib/parts/directory'
import { inspect, type Offer } from '~/lib/parts/submit'

const props = defineProps<{ parts: Part[] }>()
const { t } = useI18n()
const repo = ref(''), busy = ref(false), problem = ref('')
const offers = shallowRef<Offer[]>([])
const listed = computed(() => new Map(props.parts.map((p) => [p.card.package.name, p.card.package.version])))
watch(repo, () => { offers.value = []; problem.value = '' })
async function check() {
  busy.value = true
  problem.value = ''
  try {
    offers.value = await inspect(repo.value, new Set(listed.value.keys()))
  } catch (e) { problem.value = e instanceof Error ? e.message : String(e) }
  busy.value = false
}
</script>

<template>
  <section id="submit" class="mt-24 scroll-mt-20 border-t border-default pt-10">
    <div class="grid gap-8 lg:grid-cols-2 lg:gap-14">
      <div>
        <h2 class="wide text-3xl font-semibold text-highlighted">{{ t('parts.submit.title') }}</h2>
        <p class="mt-3 max-w-prose text-toned">{{ t('parts.submit.body') }}</p>
        <p class="mt-3 max-w-prose text-sm text-muted">{{ t('parts.submit.names') }}</p>
      </div>
      <div class="min-w-0">
        <p class="mb-2 text-sm font-medium text-highlighted">{{ t('parts.submit.create') }}</p>
        <PartsPartCode code="npx livwerk registry" />
        <form class="mt-5" @submit.prevent="check">
          <label for="part-repo" class="mb-2 block text-sm font-medium text-highlighted">{{ t('parts.submit.repo') }}</label>
          <div class="flex gap-2">
            <input id="part-repo" v-model="repo" required autocomplete="off" spellcheck="false" placeholder="ada/my-parts" class="figure min-w-0 flex-1 rounded-lg border border-accented bg-default px-3 py-2 text-sm">
            <UButton type="submit" size="lg" variant="solid" :loading="busy">{{ t('parts.submit.check') }}</UButton>
          </div>
        </form>
        <p v-if="problem" role="alert" class="mt-3 text-sm text-error">{{ problem }}</p>
        <ul v-if="offers.length" class="mt-4 divide-y divide-default border-y border-default">
          <li v-for="offer in offers" :key="offer.name" class="py-3">
            <div class="flex flex-wrap items-center gap-x-4 gap-y-2">
              <span class="figure min-w-0 flex-1 truncate text-sm text-highlighted">{{ offer.name }} {{ offer.version }}</span>
              <span v-if="listed.get(offer.name) === offer.version" class="text-sm text-muted">{{ t('parts.submit.listed') }}</span>
              <UButton v-else :to="offer.url" target="_blank" external variant="outline" trailing-icon="i-lucide-arrow-up-right">{{ t(listed.has(offer.name) ? 'parts.submit.update' : 'parts.submit.open') }}</UButton>
            </div>
            <div v-if="listed.has(offer.name) && listed.get(offer.name) !== offer.version" class="mt-3">
              <p class="mb-2 text-sm text-muted">{{ t('parts.submit.replace', { file: offer.file }) }}</p>
              <PartsPartCode :code="offer.text.trim()" />
            </div>
          </li>
        </ul>
      </div>
    </div>
  </section>
</template>
