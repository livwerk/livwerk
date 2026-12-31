import type { Ask } from './protocol'

const TYPED = /\.[mc]?ts$/

export const typed = (files: Record<string, string>): boolean => Object.keys(files).some((name) => TYPED.test(name) && !name.endsWith('.d.ts'))

export async function strip(files: Record<string, string>): Promise<Pick<Ask, 'files' | 'invalid'>> {
  const { transform } = await import('sucrase')
  const out: Record<string, string> = Object.create(null)
  const invalid: Ask['invalid'] = Object.create(null)
  for (const [name, text] of Object.entries(files)) {
    if (!TYPED.test(name) || name.endsWith('.d.ts')) {
      out[name] = text
      continue
    }
    try {
      out[name] = transform(text, { transforms: ['typescript'], disableESTransforms: true }).code
    } catch (error) {
      const e = error as { message: string; loc?: { line: number; column: number } }
      out[name] = text
      invalid[name] = { line: e.loc?.line ?? 1, column: (e.loc?.column ?? 0) + 1, text: e.message.replace(/^Error transforming [^:]*: /, '').replace(/ \(\d+:\d+\)$/, '') }
    }
  }
  return { files: out, invalid }
}
