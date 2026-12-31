import * as THREE from 'three'

type Line3 = [THREE.Vector3, THREE.Vector3]

export class Dimensions {
  readonly lines: THREE.LineSegments<THREE.BufferGeometry, THREE.LineBasicMaterial>
  private labels: HTMLSpanElement[]
  private box = new THREE.Box3()
  private spans: Line3[] = []
  visible = false

  constructor(host: HTMLElement, private format: (m: number) => string) {
    const geo = new THREE.BufferGeometry()
    geo.setAttribute('position', new THREE.BufferAttribute(new Float32Array(3 * 2 * 15), 3))
    this.lines = new THREE.LineSegments(geo, new THREE.LineBasicMaterial({ transparent: true, opacity: 0.75, toneMapped: false }))
    this.lines.frustumCulled = false
    this.labels = [0, 1, 2].map(() => {
      const el = document.createElement('span')
      el.className = 'dim-label'
      host.append(el)
      return el
    })
  }

  set(box: THREE.Box3 | null) {
    if (box && !box.isEmpty()) this.box.copy(box)
    else this.box.makeEmpty()
    const size = this.box.getSize(new THREE.Vector3())
    const order = [size.x, size.y, size.z]
    this.labels.forEach((l, i) => (l.textContent = this.format(order[i]!)))
  }

  ink(color: THREE.ColorRepresentation) {
    this.lines.material.color.set(color)
  }

  update(camera: THREE.PerspectiveCamera, width: number, height: number) {
    const on = this.visible && !this.box.isEmpty()
    this.lines.visible = on
    if (!on) {
      this.labels.forEach((l) => (l.style.display = 'none'))
      return
    }
    this.layout(camera, width, height)
    const v = new THREE.Vector3()
    this.spans.forEach(([a, b], i) => {
      const el = this.labels[i]!
      const pa = a.clone().project(camera)
      const pb = b.clone().project(camera)
      const long = Math.hypot((pa.x - pb.x) * width, (pa.y - pb.y) * height) / 2
      v.copy(a).lerp(b, 0.5).project(camera)
      const show = v.z < 1 && long > 26 && Math.abs(v.x) < 1 && Math.abs(v.y) < 1
      el.style.display = show ? '' : 'none'
      if (show) el.style.transform = `translate(-50%, -50%) translate(${(((v.x + 1) / 2) * width).toFixed(1)}px, ${(((1 - v.y) / 2) * height).toFixed(1)}px)`
    })
  }

  private layout(camera: THREE.PerspectiveCamera, width: number, height: number) {
    const { min, max } = this.box
    const mid = this.box.getCenter(new THREE.Vector3())
    const reach = camera.position.distanceTo(mid)
    const off = reach * 0.035
    const tick = reach * 0.009
    const near = { x: camera.position.x >= mid.x ? max.x : min.x, z: camera.position.z >= mid.z ? max.z : min.z }
    const sx = camera.position.x >= mid.x ? 1 : -1
    const sz = camera.position.z >= mid.z ? 1 : -1
    const v = (x: number, y: number, z: number) => new THREE.Vector3(x, y, z)
    const side = Math.abs(camera.position.x - mid.x) > Math.abs(camera.position.z - mid.z)
    const post = side ? { x: near.x, z: sz > 0 ? min.z : max.z, ox: 0, oz: -sz } : { x: sx > 0 ? min.x : max.x, z: near.z, ox: -sx, oz: 0 }
    const wide: Line3 = [v(min.x, min.y, near.z + sz * off), v(max.x, min.y, near.z + sz * off)]
    const deep: Line3 = [v(near.x + sx * off, min.y, min.z), v(near.x + sx * off, min.y, max.z)]
    const tall: Line3 = [v(post.x + post.ox * off, min.y, post.z + post.oz * off), v(post.x + post.ox * off, max.y, post.z + post.oz * off)]
    this.spans = [wide, tall, deep]
    const segs: THREE.Vector3[] = []
    const arms = [v(0, 0, sz), v(post.ox, 0, post.oz), v(sx, 0, 0)]
    const slants = [v(1, 0, -sz), v(post.ox, 1, post.oz), v(-sx, 0, 1)]
    this.spans.forEach(([a, b], i) => {
      const [pa, pb] = [a.clone().project(camera), b.clone().project(camera)]
      if (Math.hypot((pa.x - pb.x) * width, (pa.y - pb.y) * height) / 2 < 26) return void segs.push(...Array.from({ length: 10 }, () => a))
      segs.push(a, b)
      const mark = Math.min(tick, a.distanceTo(b) * 0.2)
      for (const p of [a, b]) {
        segs.push(p.clone().addScaledVector(arms[i]!, -off * 0.8), p.clone().addScaledVector(arms[i]!, tick))
        segs.push(p.clone().addScaledVector(slants[i]!, mark), p.clone().addScaledVector(slants[i]!, -mark))
      }
    })
    const at = this.lines.geometry.getAttribute('position') as THREE.BufferAttribute
    segs.forEach((p, i) => at.setXYZ(i, p.x, p.y, p.z))
    at.needsUpdate = true
  }

  dispose() {
    this.lines.geometry.dispose()
    this.lines.material.dispose()
    this.labels.forEach((l) => l.remove())
  }
}
