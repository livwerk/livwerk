<script setup lang="ts">
const open = defineModel<boolean>('open', { required: true })
const { t } = useI18n()
const rows: [string[], string][] = [
  [['meta', 'enter'], 'run'],
  [['meta', '.'], 'stop'],
  [['meta', 's'], 'save'],
  [['meta', 'b'], 'files'],
  [['alt', 'e'], 'examples'],
  [['alt', '1'], 'home'],
  [['alt', '2'], 'front'],
  [['alt', '3'], 'side'],
  [['alt', '4'], 'top'],
  [['alt', 'f'], 'focus'],
  [['F12'], 'definition'],
  [['F2'], 'rename'],
]
</script>

<template>
  <UModal v-model:open="open" :title="t('keys.title')">
    <template #body>
      <dl class="grid grid-cols-[auto_1fr] items-center gap-x-6 gap-y-2.5 text-sm">
        <template v-for="[keys, id] in rows" :key="id">
          <dt class="flex gap-1"><UKbd v-for="k in keys" :key="k" :value="k" size="md" /></dt>
          <dd>{{ t(`keys.${id}`) }}</dd>
        </template>
      </dl>
      <p class="mt-5 text-sm text-muted">{{ t('keys.mouse') }}</p>
    </template>
  </UModal>
</template>
