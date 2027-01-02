const gigabytes = (globalThis.navigator as Navigator & { deviceMemory?: number } | undefined)?.deviceMemory ?? 4
const MB = 1024 * 1024

export const mostKept = (gigabytes >= 8 ? 1024 : 384) * MB
export const mostWarm = (gigabytes >= 8 ? 1536 : 512) * MB
