import * as THREE from 'three'

function panel(w: number, h: number, power: number, tint = 0xffffff) {
  const mat = new THREE.MeshBasicMaterial({ color: new THREE.Color(tint).multiplyScalar(power), side: THREE.DoubleSide })
  return new THREE.Mesh(new THREE.PlaneGeometry(w, h), mat)
}

export function studioLight(renderer: THREE.WebGLRenderer, dark: boolean) {
  const room = new THREE.Scene()
  const shell = new THREE.Mesh(
    new THREE.SphereGeometry(20, 48, 24),
    new THREE.ShaderMaterial({
      side: THREE.BackSide,
      uniforms: { top: { value: dark ? 0.42 : 0.85 }, mid: { value: dark ? 0.24 : 0.66 }, low: { value: dark ? 0.12 : 0.42 } },
      vertexShader: 'varying vec3 p; void main(){ p = normalize(position); gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }',
      fragmentShader: 'varying vec3 p; uniform float top, mid, low; void main(){ float v = p.y > 0.0 ? mix(mid, top, smoothstep(0.0, 0.9, p.y)) : mix(mid, low, smoothstep(0.0, 0.5, -p.y)); gl_FragColor = vec4(vec3(v) * vec3(1.0, 0.995, 0.98), 1.0); }',
    }),
  )
  room.add(shell)
  const place = (m: THREE.Mesh, at: [number, number, number]) => {
    m.position.set(...at)
    m.lookAt(0, 0, 0)
    room.add(m)
  }
  place(panel(9, 6, dark ? 7 : 8, 0xfff6ea), [-7, 8, 7])
  place(panel(3, 10, dark ? 5 : 4.5, 0xeaf2ff), [11, 4, 2])
  place(panel(12, 2, dark ? 4 : 3.5), [0, 6, -11])
  place(panel(7, 7, 2.2), [0, 12, 0])
  const maker = new THREE.PMREMGenerator(renderer)
  const target = maker.fromScene(room, 0.025)
  maker.dispose()
  room.traverse((o) => {
    if (o instanceof THREE.Mesh) {
      o.geometry.dispose()
      ;(o.material as THREE.Material).dispose()
    }
  })
  return target
}
