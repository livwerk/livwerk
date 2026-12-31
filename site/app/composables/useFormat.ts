export function useFormat() {
  const { locale } = useI18n()
  const make = (o: Intl.NumberFormatOptions) => new Intl.NumberFormat(locale.value, o)
  const whole = computed(() => make({ maximumFractionDigits: 0 }))
  const units = computed(() => ({
    m: make({ style: 'unit', unit: 'meter', maximumFractionDigits: 2, minimumFractionDigits: 2 }),
    cm: make({ style: 'unit', unit: 'centimeter', maximumFractionDigits: 1 }),
    mm: make({ style: 'unit', unit: 'millimeter', maximumFractionDigits: 1 }),
    ms: make({ style: 'unit', unit: 'millisecond', maximumFractionDigits: 0 }),
    s: make({ style: 'unit', unit: 'second', maximumFractionDigits: 1, minimumFractionDigits: 1 }),
  }))
  const count = (n: number) => whole.value.format(n)
  const length = (m: number) => (m >= 1 ? units.value.m.format(m) : m >= 0.01 ? units.value.cm.format(m * 100) : units.value.mm.format(m * 1000))
  const size = (s: readonly number[]) => {
    const most = Math.max(...s)
    const [k, unit] = most >= 1 ? [1, units.value.m] : most >= 0.01 ? [100, units.value.cm] : [1000, units.value.mm]
    return s.map((v, i) => (i === s.length - 1 ? unit.format(v * k) : unit.formatToParts(v * k).filter((p) => !['unit', 'literal'].includes(p.type)).map((p) => p.value).join(''))).join(' × ')
  }
  const time = (ms: number) => (ms < 1000 ? units.value.ms.format(ms) : units.value.s.format(ms / 1000))
  const seconds = (n: number) => make({ style: 'unit', unit: 'second', maximumFractionDigits: 0 }).format(n)
  const bytes = (n: number) => (n < 1e6 ? make({ style: 'unit', unit: 'kilobyte', maximumFractionDigits: 0 }).format(n / 1000) : make({ style: 'unit', unit: 'megabyte', maximumFractionDigits: 1 }).format(n / 1e6))
  const percent = (k: number) => make({ style: 'percent', maximumFractionDigits: 0 }).format(k)
  const when = (t: number) => new Intl.DateTimeFormat(locale.value, { dateStyle: 'medium', timeStyle: 'short' }).format(t)
  return { count, length, size, time, seconds, bytes, percent, when }
}
