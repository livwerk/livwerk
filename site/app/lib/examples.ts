import type { Project } from './project'

export interface ExampleInfo {
  id: string
  entry: string
  order: number
  tags: string[]
  stage?: 'snownight' | 'webgpu'
  cover?: string
  world?: boolean
  text: Record<string, { title: string; blurb: string }>
}

type Sheet = Omit<ExampleInfo, 'id'> & { cover?: string }

const sheets = import.meta.glob<Sheet>('../../examples/*/example.json', { eager: true, import: 'default' })
const covers = import.meta.glob<string>('../../examples/*/*.{webp,png,jpg}', { eager: true, import: 'default', query: '?url' })
const sources = import.meta.glob<string>(['../../examples/*/**/*.{js,mjs,ts,json,md,txt,lock,svg}', '!../../examples/*/example.json'], { import: 'default', query: '?raw', exhaustive: true })

const root = '../../examples/'

export const examples: ExampleInfo[] = Object.entries(sheets)
  .map(([path, sheet]) => {
    const id = path.slice(root.length).split('/')[0]!
    return { ...sheet, id, tags: sheet.tags ?? [], cover: sheet.cover ? covers[`${root}${id}/${sheet.cover}`] : undefined }
  })
  .sort((a, b) => a.order - b.order || a.id.localeCompare(b.id))

export async function loadExample(id: string): Promise<Project | null> {
  const info = examples.find((e) => e.id === id)
  if (!info) return null
  const head = `${root}${id}/`
  const mine = Object.entries(sources).filter(([p]) => p.startsWith(head))
  const files = Object.fromEntries(await Promise.all(mine.map(async ([p, get]) => [p.slice(head.length), await get()] as const)))
  return { name: id, entry: info.entry, files, vars: {}, from: `example:${id}` }
}
