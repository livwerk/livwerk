<script setup lang="ts">
import * as THREE from 'three'
import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js'
import { makeLoader, readModel, freeModel, type Model } from '~/lib/viewer/model'
import { createForge, type ForgeRuntime } from '~/forge'
import { check, mismatch, type Release, type Values } from '~/lib/market/card'
import { message } from '~/lib/market/bundle'

const props = defineProps<{ release: Release; values: Values }>()
const canvas = ref<HTMLCanvasElement>()
const status = ref(''), failure = ref('')
let runtime: ForgeRuntime | undefined, renderer: THREE.WebGLRenderer | undefined
let controls: OrbitControls | undefined, observer: ResizeObserver | undefined, model: Model | undefined
let turn = 0, timer: ReturnType<typeof setTimeout> | undefined
const scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera(32, 1, 0.01, 100)
const draw = () => renderer?.render(scene, camera)

async function build(mine: number) {
  if (!runtime || !renderer) return
  try {
    const { release: r, values } = props
    const invalid = mismatch(r, values)
    check(!invalid, invalid)
    const entry = 'preview.livwerk.js'
    const files = Object.fromEntries(Object.entries(r.files).map(([p, text]) => ['src/' + p, text]))
    files[entry] = 'import Make from "./src/' + r.entry + '"\nMake(' + JSON.stringify(values) + ')\n'
    const result = await runtime.run({ files, entry, draft: true })
    if (turn !== mine) return
    check(result.ok && result.glb && result.report, result.error?.message ?? 'No geometry.')
    const next = await readModel(makeLoader(renderer), result.glb, true)
    if (turn !== mine) return freeModel(next)
    if (model) {
      scene.remove(model.root)
      freeModel(model)
    }
    model = next
    const sphere = model.box.getBoundingSphere(new THREE.Sphere())
    check(sphere.radius > 0 && Number.isFinite(sphere.radius), 'Empty bounds.')
    const group = model.root
    group.position.sub(sphere.center)
    group.position.divideScalar(sphere.radius)
    group.scale.divideScalar(sphere.radius)
    scene.add(group)
    draw()
    status.value = result.report.size.map(n => +n.toPrecision(3)).join(' × ') + ' m · ' + result.report.tris.toLocaleString() + ' tris'
  } catch (e) { if (turn === mine) failure.value = message(e) }
}
function queue() {
  const mine = ++turn
  clearTimeout(timer)
  runtime?.stop()
  failure.value = ''
  status.value = 'Rendering…'
  timer = setTimeout(() => build(mine), 220)
}
watch(() => props.values, queue, { deep: true })
onMounted(() => {
  try {
    const el = canvas.value!
    renderer = new THREE.WebGLRenderer({ canvas: el, antialias: true, alpha: true })
    renderer.setPixelRatio(Math.min(devicePixelRatio, 2))
    renderer.toneMapping = THREE.ACESFilmicToneMapping
    camera.position.set(2.9, 2.1, 2.7)
    controls = new OrbitControls(camera, el)
    controls.enablePan = false
    controls.addEventListener('change', draw)
    const sun = new THREE.DirectionalLight(0xfff4de, 3.2)
    sun.position.set(3, 5, 2)
    scene.add(new THREE.HemisphereLight(0xffffff, 0xc3c9dd, 2), sun)
    observer = new ResizeObserver(() => {
      if (!renderer || !el.clientWidth || !el.clientHeight) return
      renderer.setSize(el.clientWidth, el.clientHeight, false)
      camera.aspect = el.clientWidth / el.clientHeight
      camera.updateProjectionMatrix()
      draw()
    })
    observer.observe(el)
    runtime = createForge()
    queue()
  } catch (e) { failure.value = message(e) }
})
onBeforeUnmount(() => {
  turn++
  clearTimeout(timer)
  observer?.disconnect()
  runtime?.dispose()
  controls?.dispose()
  if (model) freeModel(model)
  renderer?.dispose()
})
</script>

<template>
  <figure class="space-y-1">
    <canvas ref="canvas" class="h-44 w-full rounded-md bg-elevated" :class="failure && 'opacity-25'" aria-label="Drag to orbit, scroll to zoom" />
    <figcaption class="figure" :class="failure ? 'text-error' : 'text-muted'">{{ failure || status }}</figcaption>
  </figure>
</template>
