import { examples } from './examples'

const projects: Record<string, string> = {
  materials: 'vine-clasp', parameters: 'bicycle', 'parts-and-files': 'espresso',
  rendering: 'christmas-night', packages: 'platform-shelter', derive: 'tide-lamp', surfaces: 'waterfall-table',
}

export const study = (slug: string) => examples.find((e) => e.id === projects[slug])
