const wanted: GPUFeatureName[] = ['timestamp-query', 'float32-filterable', 'texture-compression-bc', 'texture-compression-etc2', 'texture-compression-astc', 'shader-f16', 'rg11b10ufloat-renderable', 'indirect-first-instance']

export async function connect(heavy: boolean) {
  const adapter = await navigator.gpu?.requestAdapter({ powerPreference: 'high-performance' })
  const ram = (navigator as Navigator & { deviceMemory?: number }).deviceMemory
  if (!adapter || adapter.info?.isFallbackAdapter) throw new Error('Insufficient WebGPU resources')
  const most = adapter.limits.maxBufferSize, size = 512 * 1024 ** 2
  if (heavy && ((ram && ram < 8) || adapter.limits.maxTextureDimension2D < 8192 || most < size)) throw new Error('Insufficient WebGPU resources')
  return adapter.requestDevice({
    requiredFeatures: wanted.filter(f => adapter.features.has(f)),
    requiredLimits: {
      maxBufferSize: Math.min(most, size),
      maxStorageBufferBindingSize: Math.min(adapter.limits.maxStorageBufferBindingSize, size),
      maxSampledTexturesPerShaderStage: adapter.limits.maxSampledTexturesPerShaderStage,
      maxSamplersPerShaderStage: adapter.limits.maxSamplersPerShaderStage,
      maxColorAttachmentBytesPerSample: adapter.limits.maxColorAttachmentBytesPerSample,
    },
  })
}
