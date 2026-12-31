<script setup lang="ts">
import { useProject } from '~/stores/project'
import { usePrefs } from '~/stores/prefs'

const { t } = useI18n()
const files = useProject()
const prefs = usePrefs()
const { marks } = useMarks()
const bad = computed(() => new Set(marks.value.filter((m) => m.level === 'error').map((m) => m.file)))

function title(path: string) {
  const name = path.split('/').pop()!
  const twin = files.tabs.some((p) => p !== path && p.split('/').pop() === name)
  return twin ? path : name
}
</script>

<template>
  <div class="flex h-9 shrink-0 items-stretch border-b border-default bg-muted">
    <UTooltip :text="t(prefs.saved.side ? 'files.hide' : 'files.show')">
      <button type="button" class="grid w-9 shrink-0 cursor-pointer place-items-center text-muted hover:text-highlighted" :aria-label="t(prefs.saved.side ? 'files.hide' : 'files.show')" :aria-pressed="prefs.saved.side" @click="prefs.saved.side = !prefs.saved.side">
        <UIcon name="i-lucide-folder-tree" class="size-4" />
      </button>
    </UTooltip>
    <div role="tablist" class="flex min-w-0 flex-1 overflow-x-auto [scrollbar-width:none]">
      <div v-for="p in files.tabs" :key="p" class="group flex shrink-0 items-center border-e border-default" :class="p === files.active ? 'bg-(--sheet) text-highlighted' : 'text-muted hover:text-highlighted'">
        <button type="button" role="tab" :aria-selected="p === files.active" class="figure h-full cursor-pointer ps-3 text-[0.8125rem]" :class="[files.tabs.length > 1 ? 'pe-1' : 'pe-3', bad.has(p) && 'text-error']" @click="files.show(p)" @auxclick.middle="files.close(p)">{{ title(p) }}</button>
        <button v-if="files.tabs.length > 1" type="button" class="me-1 grid size-6 cursor-pointer place-items-center rounded-xs text-dimmed hover:bg-elevated hover:text-highlighted" :aria-label="t('files.close', { name: p })" @click="files.close(p)">
          <UIcon name="i-lucide-x" class="size-3.5" />
        </button>
      </div>
    </div>
  </div>
</template>
