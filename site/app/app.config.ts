export default defineAppConfig({
  ui: {
    colors: { primary: 'steel', neutral: 'steel', error: 'red', warning: 'amber' },
    button: {
      slots: { base: 'font-medium cursor-pointer disabled:cursor-not-allowed' },
      defaultVariants: { color: 'neutral', variant: 'ghost', size: 'sm' },
    },
    tooltip: { slots: { content: 'text-xs' } },
  },
})
