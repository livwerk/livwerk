<script setup lang="ts">
import { brand } from '~/brand'
import { save } from '~/lib/zip'
import { useProject } from '~/stores/project'
import { usePrefs } from '~/stores/prefs'
import { useRun } from '~/stores/run'

const emit = defineEmits<{ projects: []; examples: []; share: []; keys: []; import: []; reset: []; picture: [] }>()
const { t } = useI18n()
const toast = useToast()
const localePath = useLocalePath()
const files = useProject()
const run = useRun()
const prefs = usePrefs()
const file = computed(() => files.project.name.replace(/[^\p{L}\p{N}._-]+/gu, '-') || 'model')

async function glb() {
  const note = toast.add({ title: t('menu.building'), description: t('menu.buildingWhy'), duration: 0 })
  const data = await run.finest()
  toast.remove(note.id)
  if (data) save(`${file.value}.glb`, data, 'model/gltf-binary')
  else toast.add({ title: t('menu.notBuilt'), color: 'warning' })
}
async function render(mode: 'image' | 'video') {
  const note = toast.add({ title: t(mode === 'image' ? 'menu.rendering' : 'menu.filming'), description: t('menu.renderWhy'), duration: 0 })
  try {
    const media = await run.render(mode)
    if (!media?.length) {
      if (run.error) toast.add({ title: run.error.message, color: 'warning' })
      return
    }
    const first = media[0]!
    if (media.length === 1) {
      save(first.name === 'render.png' || first.name === 'film.mp4' || first.name === 'film.webm' ? file.value + first.name.slice(first.name.lastIndexOf('.')) : first.name, first.bytes, first.type)
    } else {
      const { zipSync } = await import('fflate')
      const archive = zipSync(Object.fromEntries(media.map((item, i) => [`${i + 1}-${item.name}`, new Uint8Array(item.bytes)])), { level: 0 })
      save(file.value + '-renders.zip', archive as BlobPart, 'application/zip')
    }
  } finally {
    toast.remove(note.id)
  }
}

const zip = useProjectZip()

const menu = computed(() => [
  [
    { label: t('menu.glb'), icon: 'i-lucide-box', disabled: !run.glb, onSelect: glb },
    { label: t('menu.zip'), icon: 'i-lucide-file-archive', onSelect: () => zip(files.project) },
    ...(Object.keys(files.project.vars).length ? [{ label: t('menu.sourceZip'), icon: 'i-lucide-file-code', onSelect: () => zip(files.project, true) }] : []),
    { label: t('menu.picture'), icon: 'i-lucide-image', disabled: !run.glb, onSelect: () => emit('picture') },
  ],
  [
    { label: t('menu.render'), icon: 'i-lucide-aperture', disabled: run.booting || run.running, onSelect: () => render('image') },
    { label: t('menu.film'), icon: 'i-lucide-clapperboard', disabled: run.booting || run.running, onSelect: () => render('video') },
  ],
  [{ label: t('menu.import'), icon: 'i-lucide-folder-open', onSelect: () => emit('import') }],
])
const more = computed(() => [
  [
    { label: t('play.auto'), type: 'checkbox' as const, checked: prefs.saved.auto, onUpdateChecked: (v: boolean) => (prefs.saved.auto = v) },
    { label: t('play.check'), type: 'checkbox' as const, checked: prefs.saved.check, onUpdateChecked: (v: boolean) => { prefs.saved.check = v; run.start() } },
    { label: t('play.wrap'), type: 'checkbox' as const, checked: prefs.saved.wrap, onUpdateChecked: (v: boolean) => (prefs.saved.wrap = v) },
    { label: t('play.simple'), type: 'checkbox' as const, checked: prefs.saved.simpleEditor, onUpdateChecked: (v: boolean) => (prefs.saved.simpleEditor = v) },
  ],
  [
    { label: t('keys.title'), icon: 'i-lucide-keyboard', onSelect: () => emit('keys') },
    { label: t('nav.docs'), icon: 'i-lucide-book-open', to: localePath('/docs'), target: '_blank' },
    { label: t('play.reset'), icon: 'i-lucide-rotate-ccw', onSelect: () => emit('reset') },
  ],
])
</script>

<template>
  <header class="flex min-h-13 shrink-0 items-center gap-1 border-b border-default bg-(--sheet) ps-2 pe-1 sm:min-h-14 sm:ps-4 sm:pe-3">
    <NuxtLink :to="localePath('/')" class="wide me-1 text-lg sm:me-4 font-bold text-highlighted"><img src="/mark.svg" width="24" height="24" alt="" class="inline-block sm:me-2 align-middle" /><span class="hidden sm:inline">{{ brand.name }}</span></NuxtLink>
    <UButton class="rounded-lg bg-muted" icon="i-lucide-folder-open" :aria-label="t('projects.title')" :disabled="!files.loaded" @click="emit('projects')"><span class="hidden sm:inline">{{ t('projects.title') }}</span></UButton>
    <UButton class="rounded-lg" icon="i-lucide-layout-grid" :aria-label="t('examples.title')" @click="emit('examples')"><span class="hidden sm:inline">{{ t('examples.title') }}</span></UButton>
    <label class="hidden min-w-0 items-center md:flex">
      <span class="sr-only">{{ t('play.name') }}</span>
      <input v-model="files.project.name" maxlength="80" spellcheck="false" placeholder="untitled" @blur="files.project.name = files.project.name.trim() || 'untitled'" class="figure h-7 w-36 min-w-0 rounded-md bg-transparent px-1.5 text-[0.8125rem] text-toned hover:bg-elevated focus:bg-(--sheet)">
    </label>
    <UTooltip v-if="files.saveFailed" :text="t('play.saveFailed')"><UIcon name="i-lucide-cloud-off" class="shrink-0 text-warning" :aria-label="t('play.saveFailed')" /></UTooltip>

    <span v-else-if="files.loaded" class="hidden shrink-0 text-xs text-muted xl:inline" role="status">{{ t(files.saving ? 'projects.saving' : 'play.saved') }}</span>

    <div class="ms-auto flex items-center gap-1">
      <UTooltip :text="t('play.autoHint')">
        <button type="button" role="switch" :aria-checked="prefs.saved.auto" class="hidden h-7 cursor-pointer items-center gap-2 px-2 text-xs font-medium text-toned hover:text-highlighted lg:flex" @click="prefs.saved.auto = !prefs.saved.auto">
          <span class="size-2.5 rounded-full border border-inverted" :class="prefs.saved.auto && 'bg-inverted'" />{{ t('play.auto') }}
        </button>
      </UTooltip>
      <UButton v-if="run.running" variant="outline" icon="i-lucide-square" @click="run.stop()">{{ t('play.stop') }}<span v-if="run.phase === 'video' && run.status.frames" class="figure">{{ t('menu.frames', { count: run.status.frames }) }}</span></UButton>
      <UTooltip v-else :text="t('play.run')" :kbds="['meta', 'enter']">
        <UButton class="rounded-lg bg-(--mark) px-3 text-(--on-mark) hover:bg-[#d3e144]" variant="solid" icon="i-lucide-play" :disabled="run.booting || (run.villa && !run.gpuReady)" @click="run.start()">{{ t('play.run') }}</UButton>
      </UTooltip>
      <UButton icon="i-lucide-link" :aria-label="t('play.share')" @click="emit('share')"><span class="hidden lg:inline">{{ t('play.share') }}</span></UButton>
      <UDropdownMenu :items="menu">
        <UButton icon="i-lucide-download" :aria-label="t('play.export')"><span class="hidden lg:inline">{{ t('play.export') }}</span></UButton>
      </UDropdownMenu>
      <span class="hidden sm:contents"><ThemeButton /></span>
      <UDropdownMenu :items="more">
        <UButton icon="i-lucide-ellipsis" :aria-label="t('play.more')" />
      </UDropdownMenu>
    </div>
  </header>
</template>
