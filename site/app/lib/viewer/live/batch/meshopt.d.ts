declare module 'three/examples/jsm/libs/meshopt_simplifier.module.js' {
  type Flag = 'LockBorder' | 'Sparse' | 'ErrorAbsolute' | 'Prune' | 'Regularize' | 'Permissive'
  export const MeshoptSimplifier: {
    ready: Promise<void>
    supported: boolean
    getScale(positions: Float32Array, stride: number): number
    simplifyWithAttributes(indices: Uint32Array, positions: Float32Array, stride: number, attributes: Float32Array, attributeStride: number, weights: number[], lock: Uint8Array | null, count: number, error: number, flags?: Flag[]): [Uint32Array, number]
  }
}
