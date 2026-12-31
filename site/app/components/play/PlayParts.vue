<script setup lang="ts">
import { useRun } from '~/stores/run'

const { t } = useI18n()
const f = useFormat()
const run = useRun()
const list = computed(() => run.report?.objects ?? [])
</script>

<template>
  <div class="scroll-thin h-full overflow-auto">
    <table v-if="list.length" class="w-full text-[0.8125rem]">
      <thead class="sticky top-0 bg-default text-start text-muted">
        <tr>
          <th class="px-3 py-1.5 text-start font-medium">{{ t('parts.name') }}</th>
          <th class="px-3 py-1.5 text-end font-medium">{{ t('parts.size') }}</th>
          <th class="px-3 py-1.5 text-end font-medium">{{ t('parts.tris') }}</th>
        </tr>
      </thead>
      <tbody>
        <tr v-for="o in list" :key="o.id" class="cursor-pointer border-t border-muted hover:bg-elevated" :class="o.id === run.selected && 'bg-elevated text-highlighted'" @click="run.selected = o.id; run.gotoPart(o.id)">
          <td class="figure px-3 py-1"><button type="button" class="cursor-pointer text-start">{{ o.id }}</button></td>
          <td class="px-3 py-1 text-end whitespace-nowrap text-toned">{{ f.size(o.size) }}</td>
          <td class="figure px-3 py-1 text-end text-toned">{{ f.count(o.tris) }}</td>
        </tr>
      </tbody>
    </table>
    <p v-else class="p-4 text-sm text-muted">{{ t('params.wait') }}</p>
  </div>
</template>
