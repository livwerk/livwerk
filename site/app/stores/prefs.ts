import { defineStore } from 'pinia'
import { useLocalStorage } from '@vueuse/core'

export const usePrefs = defineStore('prefs', () => {
  const saved = useLocalStorage('site-play', {
    auto: true,
    check: true,
    split: 46,
    side: false,
    dockSize: 30,
    phone: 52,
    grid: false,
    dims: false,
    spin: false,
    wire: false,
    live: false,
    light: 'auto',
    cinema: false,
    quality: 'auto',
    style: 'model',
    wrap: true,
    fontSize: 13,
    simpleEditor: false,
  }, { mergeDefaults: true })
  return { saved }
})
