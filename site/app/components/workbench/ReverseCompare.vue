<script setup lang="ts">
import * as T from 'three'
import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js'
import { GLTFLoader } from 'three/examples/jsm/loaders/GLTFLoader.js'
import { MeshoptDecoder } from 'three/examples/jsm/libs/meshopt_decoder.module.js'
import type { Packed } from '~/lib/reverse/mesh'
import { release, resources } from '~/lib/viewer/model'

const props = defineProps<{ source: Packed[]; built: ArrayBuffer | null }>()
const holder = ref<HTMLDivElement>()
const modes = ['Source', 'Rebuilt', 'Overlay'] as const
const mode = ref<typeof modes[number]>('Source')
const error = ref('')
const ready = ref(false)
const scene = new T.Scene(), original = new T.Group(), trace = new T.Group()
const camera = new T.PerspectiveCamera(35, 1, 0.01, 100)
const traceMat = new T.MeshBasicMaterial({ color: 0x22d3ee, transparent: true, opacity: 0.28, wireframe: true, depthWrite: false, depthTest: false })
let renderer: T.WebGLRenderer | undefined, controls: OrbitControls | undefined, resize: ResizeObserver | undefined
let generated: T.Group | undefined, sequence = 0
const draw = () => renderer?.render(scene, camera)

function show() {
  original.visible = mode.value === 'Source'
  trace.visible = mode.value === 'Overlay'
  if (generated) generated.visible = !original.visible
  draw()
}
function reset() {
  if (!controls) return
  const box = new T.Box3().setFromObject(original)
  if (generated) box.expandByObject(generated)
  const center = box.getCenter(new T.Vector3()), radius = box.getSize(new T.Vector3()).length() * 0.5
  const distance = 1.05 * radius / Math.sin(Math.atan(Math.tan(camera.fov * Math.PI / 360) * Math.min(1, camera.aspect)))
  camera.near = radius / 500
  camera.far = distance * 100
  camera.position.set(1, 0.65, 1.4).setLength(distance).add(center)
  camera.updateProjectionMatrix()
  controls.target.copy(center)
  controls.update()
  draw()
}
function drop(group: T.Group) {
  scene.remove(group)
  release(resources({ root: group, box: new T.Box3(), clips: [], names: new Map(), parts: new Map() }))
}
async function update() {
  const ticket = ++sequence
  if (!renderer) return
  if (generated) drop(generated)
  generated = undefined
  ready.value = false
  mode.value = 'Source'
  show()
  if (!props.built) return
  error.value = ''
  try {
    const manager = new T.LoadingManager().setURLModifier(() => { throw new Error('External resource blocked.') })
    const loader = new GLTFLoader(manager).setMeshoptDecoder(MeshoptDecoder)
    const { scene: group } = await loader.parseAsync(props.built, '')
    if (sequence !== ticket) return drop(group)
    generated = group
    scene.add(group)
    ready.value = true
    mode.value = 'Rebuilt'
    show()
  } catch {
    if (sequence === ticket) error.value = 'Cannot display the built GLB here.'
  }
}
watch(mode, show)
watch(() => props.built, update)
onMounted(() => {
  const el = holder.value!
  try {
    renderer = new T.WebGLRenderer({ antialias: true, alpha: true })
    renderer.setPixelRatio(Math.min(2, window.devicePixelRatio))
    el.appendChild(renderer.domElement)
    controls = new OrbitControls(camera, renderer.domElement)
    controls.addEventListener('change', draw)
    const front = new T.DirectionalLight(0xfffaf0, 2.7), back = new T.DirectionalLight(0xddeaff, 2)
    front.position.set(2, 4, 3)
    back.position.set(-3, 1, -2)
    scene.add(original, trace, front, back, new T.HemisphereLight(0xffffff, 0xcad6e3, 1.8))
    for (const { mat, pos, tris, rgb, nrm } of props.source) {
      const geometry = new T.BufferGeometry()
      geometry.setAttribute('position', new T.BufferAttribute(pos, 3))
      geometry.setIndex(new T.BufferAttribute(tris, 1))
      if (rgb) geometry.setAttribute('color', new T.BufferAttribute(rgb, 3))
      if (nrm) geometry.setAttribute('normal', new T.BufferAttribute(nrm, 3))
      else geometry.computeVertexNormals()
      const look = new T.MeshStandardMaterial({ color: mat.color, metalness: mat.metal, roughness: mat.rough, vertexColors: !!rgb, side: T.DoubleSide, transparent: mat.alpha < 1, opacity: mat.alpha, flatShading: !nrm })
      original.add(new T.Mesh(geometry, look))
      const lines = new T.Mesh(geometry, traceMat)
      lines.renderOrder = 20
      trace.add(lines)
    }
    const size = () => {
      if (!el.clientWidth || !el.clientHeight) return
      camera.aspect = el.clientWidth / el.clientHeight
      renderer?.setSize(el.clientWidth, el.clientHeight)
      reset()
    }
    resize = new ResizeObserver(size)
    resize.observe(el)
    size()
    void update()
  } catch {
    error.value = 'WebGL preview unavailable. You can still open a successful build.'
  }
})
onBeforeUnmount(() => {
  sequence++
  resize?.disconnect()
  controls?.dispose()
  if (generated) drop(generated)
  drop(original)
  traceMat.dispose()
  renderer?.dispose()
  renderer = undefined
})
</script>

<template>
  <div>
    <div ref="holder" class="h-48 w-full overflow-hidden rounded-md bg-elevated" aria-label="Drag to orbit, scroll to zoom" />
    <div class="mt-2 flex flex-wrap items-center gap-1">
      <button v-for="item in modes" :key="item" type="button" :aria-pressed="item === mode" :disabled="item !== 'Source' && !ready" @click="mode = item">{{ item }}</button>
      <button type="button" class="ms-auto" @click="reset">Fit</button>
    </div>
    <p class="mt-1 text-muted">{{ mode === 'Overlay' ? 'Cyan wire = source triangles' : 'Drag to orbit · Scroll to zoom' }}</p>
    <p v-if="error" role="alert" class="text-error">{{ error }}</p>
  </div>
</template>

<style scoped>
button { padding: .25rem .4rem; border-radius:.35rem; cursor:pointer; }
button[aria-pressed=true] { background:var(--ui-bg-inverted); color:var(--ui-text-inverted); }
button:disabled { opacity:.4; cursor:default; }
</style>
