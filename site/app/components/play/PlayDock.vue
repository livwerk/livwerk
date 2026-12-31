<script setup lang="ts" generic="T extends string">
defineProps<{ tabs: { id: T; label: string; count?: number; bad?: boolean }[] }>()
const tab = defineModel<T>({ required: true })
const id = useId()
</script>

<template>
  <section class="flex h-full min-h-0 flex-col bg-default">
    <div role="tablist" class="flex min-h-10 shrink-0 items-stretch overflow-x-auto border-b border-default bg-muted px-2 [scrollbar-width:none]">
      <button v-for="x in tabs" :id="`${id}-${x.id}`" :key="x.id" type="button" role="tab" :aria-selected="x.id === tab" class="flex shrink-0 cursor-pointer items-center gap-1.5 px-2 text-[0.8125rem]" :class="x.id === tab ? 'font-semibold text-highlighted shadow-[inset_0_-2px_0_var(--ui-text-highlighted)]' : 'text-muted hover:text-highlighted'" @click="tab = x.id">
        {{ x.label }}
        <span v-if="x.count" class="figure rounded-xs px-1 text-xs leading-4.5" :class="x.bad ? 'bg-error text-inverted' : 'bg-accented text-highlighted'">{{ x.count }}</span>
      </button>
      <div class="ms-auto flex items-center"><slot name="end" /></div>
    </div>
    <div role="tabpanel" :aria-labelledby="`${id}-${tab}`" class="min-h-0 flex-1"><slot /></div>
  </section>
</template>
