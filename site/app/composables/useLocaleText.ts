export function useLocaleText() {
  const { locale, fallbackLocale } = useI18n()
  return <T extends object>(text: Record<string, T> | undefined): Partial<T> => {
    if (!text) return {}
    return { ...text[String(fallbackLocale.value)], ...text[locale.value] }
  }
}
