import type { Project } from '~/lib/project'
import { packZip, save } from '~/lib/zip'

export function useProjectZip() {
  const toast = useToast()
  const { t } = useI18n()
  return (project: Project, source = false) => {
    const name = project.name.replace(/[^\p{L}\p{N}._-]+/gu, '-') || 'model'
    const data = source ? { ...project, vars: {} } : project
    const bytes = packZip(data, names => toast.add({ title: t('menu.zipPending', { names: names.join(', ') }), color: 'warning' }))
    save(name + (source ? '-source.zip' : '.zip'), bytes as BlobPart, 'application/zip')
  }
}
