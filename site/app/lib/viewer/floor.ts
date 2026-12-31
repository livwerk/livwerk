import * as THREE from 'three'
import { HorizontalBlurShader } from 'three/examples/jsm/shaders/HorizontalBlurShader.js'
import { VerticalBlurShader } from 'three/examples/jsm/shaders/VerticalBlurShader.js'

const SIZE = 512

export class ContactShadow {
  readonly group = new THREE.Group()
  private target = new THREE.WebGLRenderTarget(SIZE, SIZE)
  private swap = new THREE.WebGLRenderTarget(SIZE, SIZE)
  private camera = new THREE.OrthographicCamera(-0.5, 0.5, 0.5, -0.5, 0, 1)
  private plane: THREE.Mesh<THREE.PlaneGeometry, THREE.MeshBasicMaterial>
  private blur: THREE.Mesh
  private depth = new THREE.MeshDepthMaterial({ side: THREE.DoubleSide, depthTest: false, depthWrite: false, blending: THREE.CustomBlending, blendEquation: THREE.MaxEquation, blendSrc: THREE.OneFactor, blendDst: THREE.OneFactor })
  private across = new THREE.ShaderMaterial({ ...HorizontalBlurShader, uniforms: THREE.UniformsUtils.clone(HorizontalBlurShader.uniforms), depthTest: false })
  private down = new THREE.ShaderMaterial({ ...VerticalBlurShader, uniforms: THREE.UniformsUtils.clone(VerticalBlurShader.uniforms), depthTest: false })

  constructor() {
    this.depth.onBeforeCompile = (s) => {
      s.fragmentShader = s.fragmentShader.replace(/gl_FragColor = vec4\( vec3\( 1\.0 - fragCoordZ \), opacity \);/, 'float near = 1.0 - fragCoordZ; gl_FragColor = vec4(vec3(0.0), near * near * near);')
    }
    this.plane = new THREE.Mesh(new THREE.PlaneGeometry(1, 1).rotateX(-Math.PI / 2), new THREE.MeshBasicMaterial({ map: this.target.texture, transparent: true, depthWrite: false, toneMapped: false }))
    this.plane.scale.z = -1
    this.plane.material.side = THREE.DoubleSide
    this.plane.renderOrder = -1
    this.blur = new THREE.Mesh(new THREE.PlaneGeometry(1, 1).rotateX(-Math.PI / 2))
    this.blur.visible = false
    this.camera.rotation.x = Math.PI / 2
    this.group.add(this.plane, this.blur, this.camera)
  }

  render(renderer: THREE.WebGLRenderer, scene: THREE.Scene, box: THREE.Box3, dark: boolean) {
    const size = box.getSize(new THREE.Vector3())
    const mid = box.getCenter(new THREE.Vector3())
    const span = Math.max(size.x, size.z, 1e-3) * 1.7
    const reach = Math.min(Math.max(size.y, 1e-3), span * 0.55)
    this.group.position.set(mid.x, box.min.y, mid.z)
    this.plane.scale.set(span, 1, -span)
    this.blur.scale.set(span, 1, span)
    this.plane.material.opacity = dark ? 0.85 : 0.6
    Object.assign(this.camera, { left: -span / 2, right: span / 2, top: span / 2, bottom: -span / 2, near: -reach * 0.002, far: reach })
    this.camera.updateProjectionMatrix()
    this.plane.visible = false
    const keep = { bg: scene.background, over: scene.overrideMaterial, alpha: renderer.getClearAlpha(), auto: renderer.shadowMap.autoUpdate }
    scene.background = null
    scene.overrideMaterial = this.depth
    renderer.shadowMap.autoUpdate = false
    renderer.setClearAlpha(0)
    renderer.setRenderTarget(this.target)
    renderer.clear()
    renderer.render(scene, this.camera)
    scene.overrideMaterial = null
    for (const k of [1.5, 0.6]) this.soften(renderer, k)
    renderer.setRenderTarget(null)
    renderer.setClearAlpha(keep.alpha)
    renderer.shadowMap.autoUpdate = keep.auto
    scene.background = keep.bg
    scene.overrideMaterial = keep.over
    this.plane.visible = true
  }

  private soften(renderer: THREE.WebGLRenderer, k: number) {
    this.blur.visible = true
    this.blur.material = this.across
    this.across.uniforms.tDiffuse!.value = this.target.texture
    this.across.uniforms.h!.value = k / 256
    renderer.setRenderTarget(this.swap)
    renderer.clear()
    renderer.render(this.blur, this.camera)
    this.blur.material = this.down
    this.down.uniforms.tDiffuse!.value = this.swap.texture
    this.down.uniforms.v!.value = k / 256
    renderer.setRenderTarget(this.target)
    renderer.clear()
    renderer.render(this.blur, this.camera)
    this.blur.visible = false
  }

  dispose() {
    this.target.dispose()
    this.swap.dispose()
    this.plane.geometry.dispose()
    this.plane.material.dispose()
    this.blur.geometry.dispose()
    this.depth.dispose()
    this.across.dispose()
    this.down.dispose()
  }
}

export function makeGrid() {
  const mat = new THREE.ShaderMaterial({
    transparent: true,
    depthWrite: false,
    uniforms: { step: { value: 0.1 }, reach: { value: 1 }, ink: { value: new THREE.Color() }, mid: { value: new THREE.Vector2() } },
    vertexShader: 'varying vec2 w; void main(){ vec4 p = modelMatrix * vec4(position, 1.0); w = p.xz; gl_Position = projectionMatrix * viewMatrix * p; }',
    fragmentShader: `varying vec2 w; uniform float step, reach; uniform vec3 ink; uniform vec2 mid;
float rule(float s){ vec2 c = w / s; vec2 d = fwidth(c); vec2 g = abs(fract(c - 0.5) - 0.5) / max(d, 1e-6); float fade = clamp(1.0 - max(d.x, d.y) * 1.6, 0.0, 1.0); return (1.0 - min(min(g.x, g.y), 1.0)) * fade; }
void main(){ float far = 1.0 - smoothstep(0.25, 1.0, length(w - mid) / reach); float a = max(rule(step) * 0.13, rule(step * 10.0) * 0.3) * far; if (a < 0.003) discard; gl_FragColor = vec4(ink, a);
#include <colorspace_fragment>
}`,
  })
  const mesh = new THREE.Mesh(new THREE.PlaneGeometry(2, 2).rotateX(-Math.PI / 2), mat)
  mesh.renderOrder = -2
  mesh.frustumCulled = false
  return mesh
}

export function fitGrid(mesh: ReturnType<typeof makeGrid>, box: THREE.Box3) {
  const size = box.getSize(new THREE.Vector3())
  const mid = box.getCenter(new THREE.Vector3())
  const most = Math.max(size.x, size.y, size.z, 1e-3)
  const u = mesh.material.uniforms
  u.step!.value = 10 ** Math.floor(Math.log10(most / 2))
  u.reach!.value = most * 3.2
  u.mid!.value.set(mid.x, mid.z)
  mesh.scale.setScalar(most * 3.2)
  mesh.position.set(mid.x, box.min.y - most * 0.0004, mid.z)
}
