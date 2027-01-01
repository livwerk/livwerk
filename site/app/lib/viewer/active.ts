import { shallowRef } from 'vue'
import type * as THREE from 'three'
import type { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js'
import type { DisplayInfo } from './display'
import type { Stage } from './stage'
import type { Model } from './model'

export const activeView = shallowRef<{
  scene: THREE.Scene
  camera: THREE.PerspectiveCamera
  controls: OrbitControls
  canvas: HTMLCanvasElement
  model: Model
  touch: () => void
} | null>(null)

export const sceneStage = shallowRef<Pick<Stage, 'configure' | 'focus' | 'moment' | 'seek'> | null>(null)
export const sceneInfo = shallowRef<DisplayInfo | null>(null)
