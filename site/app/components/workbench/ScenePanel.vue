<script setup lang="ts">
import { activeView, sceneInfo as info, sceneStage as stage } from '~/lib/viewer/active'
import type { Detail, Scope } from '~/lib/viewer/display'
import { useRun } from '~/stores/run'

const run = useRun()
const scopes: Scope[] = ['All', 'Solo', 'Context', 'Nearby']
const details: Detail[] = ['Auto', 'Demand', 'Full']
const selected = computed(() => activeView.value?.model.parts.has(run.selected) ? run.selected : '')

function isolate(scope: Scope) {
  const anchor = scope === 'All' ? '' : selected.value
  stage.value?.configure({ scope, anchor })
  if (anchor || scope === 'Nearby') stage.value?.focus(anchor)
}

function frame() {
  stage.value?.focus(info.value?.scope === 'Nearby' ? info.value.anchor : selected.value)
}

function radius(e: Event) {
  stage.value?.configure({ radius: +(e.target as HTMLInputElement).value })
}
</script>

<template>
  <div v-if="activeView && info" class="space-y-3 p-3 text-xs">
    <div class="flex items-center justify-between gap-2">
      <span class="min-w-0 truncate font-medium" :title="selected">{{ selected || 'View center' }}</span>
      <UButton size="xs" icon="i-lucide-focus" @click="frame">{{ info.scope === 'Nearby' ? 'Frame area' : 'Frame' }}</UButton>
    </div>
    <div class="flex flex-wrap gap-1">
      <UButton v-for="s in scopes" :key="s" size="xs" :aria-pressed="info.scope === s" :class="info.scope === s ? 'bg-inverted text-inverted' : ''" :disabled="!selected && (s === 'Solo' || s === 'Context')" @click="isolate(s)">{{ s }}</UButton>
    </div>
    <p v-if="info.scope !== 'All'" class="truncate text-muted">{{ info.scope }} · {{ info.anchor || 'View center' }}</p>
    <p v-else-if="!selected" class="text-muted">Select a part to isolate it or fade its surroundings.</p>
    <label v-if="info.scope === 'Nearby'" class="flex items-center gap-2">
      Radius <input class="min-w-0 flex-1" type="range" min="0.1" max="5" step="0.1" :value="info.radius" @input="radius"> {{ info.radius }}×
    </label>
    <div class="space-y-2 border-t border-default pt-3">
      <div class="flex flex-wrap gap-1">
        <UButton v-for="d in details" :key="d" size="xs" :aria-pressed="info.detail === d" :class="info.detail === d ? 'bg-inverted text-inverted' : ''" @click="stage?.configure({ detail: d })">{{ d }}</UButton>
      </div>
      <p class="figure text-toned">{{ info.visible }} / {{ info.total }} meshes · {{ info.reused }} reused</p>
      <p v-if="info.pending" class="text-muted">Refining…</p>
      <p v-if="info.demand" class="text-muted">Zoom in or select a part for detail. Boxes mark deferred meshes.</p>
      <p v-else class="text-muted">{{ info.detail === 'Auto' ? 'Large scenes switch to on-demand detail.' : 'All meshes in scope, regardless of size.' }}</p>
    </div>
  </div>
  <p v-else class="p-3 text-xs text-muted">Run a Playground scene to inspect it.</p>
</template>
