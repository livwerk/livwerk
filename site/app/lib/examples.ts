import type { Project } from './project'
import type { First } from './viewer/framing'

export interface ExampleInfo {
  id: string
  entry: string
  order: number
  tags: string[]
  stage?: 'snownight' | 'webgpu'
  cover?: string
  world?: boolean
  first?: First
  text: Record<string, { title: string; blurb: string }>
}

type Sheet = Omit<ExampleInfo, 'id'> & { cover?: string }

const sheets = import.meta.glob<Sheet>(['../../examples/*/example.json', '!../../examples/{hidden}/**'], { eager: true, import: 'default' })
const covers = import.meta.glob<string>(['../../examples/*/*.{webp,png,jpg}', '!../../examples/{hidden}/**'], { eager: true, import: 'default', query: '?url' })
const sources = import.meta.glob<string>(['../../examples/*/**/*.{js,mjs,ts,json,md,txt,lock,svg}', '!../../examples/*/example.json', '!../../examples/{hidden}/**'], { import: 'default', query: '?raw', exhaustive: true })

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
  const read = async (folder: string, into = '') => Object.fromEntries(await Promise.all(Object.entries(sources).filter(([p]) => p.startsWith(root + folder)).map(async ([p, get]) => [into + p.slice((root + folder).length), await get()] as const)))
  const files = await read(id + '/'), sheet = JSON.parse(files['package.json'] ?? '{}') as { workspaces?: string[] }
  const shared = sheet.workspaces?.filter(w => w.startsWith('../')) ?? []
  for (const from of shared) {
    const folder = from.slice(3).replace(/\*$/, '')
    Object.assign(files, await read(folder.replace(/\/?$/, '/'), 'packages/' + (from.endsWith('*') ? '' : folder.split('/').pop() + '/')))
  }
  if (shared.length) files['package.json'] = JSON.stringify({ ...sheet, workspaces: ['packages/*'] }, null, 2) + '\n'
  return { name: id, entry: info.entry, files, vars: {}, from: `example:${id}` }
}
