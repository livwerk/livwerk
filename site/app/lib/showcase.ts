export interface Shot {
  finish?: string
  src: string
  w: number
  h: number
  text: Record<string, { title: string; text?: string }>
}

export interface Showcase {
  id: string
  order: number
  source?: { example?: string }
  text: Record<string, { title: string; blurb: string; note?: string }>
  shots: Shot[]
  facts?: { value: string; text: Record<string, { label: string }> }[]
}

const raw = import.meta.glob<Showcase>('../../showcase/*.json', { eager: true, import: 'default' })

export const showcases = Object.values(raw).filter((s) => s.shots?.length).sort((a, b) => a.order - b.order)
