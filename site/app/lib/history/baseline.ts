import { shallowRef, type ShallowRef } from 'vue'
import type { Project } from '~/lib/project'

export const baseline: ShallowRef<Project | null> = shallowRef(null)
