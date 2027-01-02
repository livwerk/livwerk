<script setup lang="ts">
import { brand } from '~/brand'
const { t } = useI18n()
const localePath = useLocalePath()
const methods = ['browser', 'cli', 'mac', 'npm', 'bun', 'wasm'] as const
type Method = typeof methods[number]
const current = ref<Method>('browser')
const released = ref({ cli: false, mac: false, npm: false, wasm: false, source: false })
const ready = computed(() => current.value === 'browser' || released.value[current.value === 'bun' ? 'npm' : current.value])
const prefix = computed(() => 'home.install.' + current.value + '.')
const run = 'run main.livwerk.js --var peaks=5 --out out'
const mac = 'livwerk-' + brand.version + '-macos-arm64'
const release = brand.repo + '/releases/tag/v' + brand.version
const commands = {
  browser: '',
  cli: '.\\livwerk.exe version\n.\\livwerk.exe ' + run,
  mac: 'curl -LO ' + release.replace('/tag/', '/download/') + '/' + mac + '.tar.gz\ntar -xzf ' + mac + '.tar.gz\n./' + mac + '/livwerk ' + run,
  npm: 'npm install @livwerk/cli@' + brand.version + '\nnpx livwerk ' + run,
  bun: 'bun add @livwerk/cli@' + brand.version + '\nbun --bun run livwerk ' + run,
  wasm: 'npm install @livwerk/wasm@' + brand.version,
}
const embed = "import { run } from '@livwerk/wasm'\nconst { glb, report } = await run('import { box } from \"livwerk\"; box(\"seat\", { size: [1, 0.05, 0.4] })')\nconsole.log(glb.byteLength, report)"
const copied = ref(false)
const copy = async () => {
  await navigator.clipboard.writeText(commands[current.value])
  copied.value = true
  setTimeout(() => { copied.value = false }, 1800)
}
onMounted(async () => {
  try {
    const state = await $fetch<typeof released.value & { version: string }>('/releases.json')
    if (state.version === brand.version) released.value = state
  } catch {}
})
</script>

<template>
  <section id="install" class="page scroll-mt-16 pt-20 md:pt-28">
    <div class="mb-9 flex flex-wrap items-end justify-between gap-6">
      <div>
        <p class="eyebrow mb-5 text-muted">Livwerk / {{ brand.version }}</p>
        <h2 class="home-title">{{ t('home.install.title') }}</h2>
        <p class="mt-3 max-w-prose text-toned">{{ t('home.install.intro') }}</p>
      </div>
      <a href="/main.livwerk.js" download="main.livwerk.js" class="inline-flex items-center gap-2 font-medium hover:underline"><UIcon name="i-lucide-download" />{{ t('home.install.download') }}</a>
    </div>
    <p class="mb-6 flex items-start gap-2 border-s-2 border-(--mark) ps-3 text-sm text-toned">{{ t('nav.unstable') }}</p>
    <div class="grid gap-5 md:grid-cols-[1fr_2fr] md:gap-10">
      <div role="group" :aria-label="t('home.install.choose')" class="flex flex-wrap items-start gap-1 self-start md:grid md:gap-0 md:border-t md:border-default">
        <button v-for="m in methods" :key="m" type="button" class="flex cursor-pointer items-center justify-between rounded-sm px-3 py-2 text-start text-sm md:rounded-none md:border-b md:border-default md:px-4 md:py-4" :aria-pressed="m === current" :class="m === current ? 'bg-inverted text-inverted' : 'hover:bg-muted'" @click="current = m; copied = false">
          <span><span class="font-semibold md:text-lg">{{ t('home.install.' + m + '.label') }}</span><span class="hidden opacity-80 md:block">{{ t('home.install.' + m + '.platform') }}</span></span>
          <UIcon v-if="m === current" class="hidden md:block" name="i-lucide-arrow-right" />
        </button>
      </div>
      <div class="min-w-0 rounded-sm bg-muted p-5 sm:p-8" aria-live="polite">
        <p class="eyebrow text-muted">{{ t(prefix + 'platform') }}</p>
        <h3 class="mt-4 text-2xl font-semibold tracking-tight text-highlighted">{{ t(prefix + 'head') }}</h3>
        <p class="mt-3 max-w-prose text-toned">{{ t(prefix + 'body') }}</p>
        <p v-if="!ready" class="mt-4 text-sm font-semibold text-warning">{{ t('home.install.pending') }}</p>
        <div v-if="current !== 'browser'" class="mt-5 overflow-hidden rounded-sm bg-[#181b1a] text-white">
          <button v-if="ready" type="button" class="float-end m-3 cursor-pointer rounded-sm p-2 hover:bg-white/15" :aria-label="t(copied ? 'docs.copied' : 'docs.copy')" @click="copy"><UIcon :name="copied ? 'i-lucide-check' : 'i-lucide-copy'" /></button>
          <pre class="scroll-thin overflow-auto p-5 text-sm leading-6" tabindex="0"><code>{{ commands[current] }}</code></pre>
        </div>
        <HomeSnippet v-if="current === 'wasm'" class="mt-4" :code="embed" :file="t('home.install.embed')" />
        <p v-else-if="current !== 'browser'" class="mt-4 text-sm text-muted">{{ t('home.install.local') }}</p>
        <div class="mt-6 flex flex-wrap items-center gap-6">
          <UButton v-if="current === 'browser'" :to="localePath({ path: '/playground', query: { example: 'ripple-lamp' } })" size="lg" trailing-icon="i-lucide-arrow-up-right">{{ t(prefix + 'action') }}</UButton>
          <UButton v-if="(current === 'cli' || current === 'mac') && ready" :to="release" external size="lg">{{ t(prefix + 'action') }}</UButton>
          <NuxtLink :to="localePath(current === 'browser' ? '/docs/first-model' : '/docs/command-line')" class="text-sm font-semibold hover:underline">{{ t(current === 'browser' ? 'docs.start' : 'home.install.docs') }}</NuxtLink>
        </div>
      </div>
    </div>
    <div class="mt-6 flex flex-wrap gap-x-6 gap-y-3 text-sm text-muted">
      <a href="/license.txt" class="hover:underline">{{ t('home.install.license') }}</a>
      <a href="/third-party.txt" class="hover:underline">{{ t('home.install.notices') }}</a>
      <a v-if="released.source" :href="brand.repo" class="hover:underline">{{ t('home.install.source') }}</a>
      <a href="mailto:livwerk@proton.me" class="hover:underline">livwerk@proton.me</a>
    </div>
  </section>
</template>
