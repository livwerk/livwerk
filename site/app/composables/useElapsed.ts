import { useRun } from '~/stores/run'

export function useElapsed() {
  const run = useRun()
  const spent = ref(0)
  let clock: ReturnType<typeof setInterval> | undefined
  watch(() => run.running && run.since, (since) => {
    clearInterval(clock)
    spent.value = 0
    if (since) clock = setInterval(() => (spent.value = Math.floor((performance.now() - since) / 1000)), 250)
  }, { immediate: true })
  onBeforeUnmount(() => clearInterval(clock))
  return spent
}
