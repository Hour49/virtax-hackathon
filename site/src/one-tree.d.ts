export const BOX: readonly [number, number]
export type TreeOptions = { size?: number; words?: boolean; now?: number; shared?: 'next' | 'real'; name?: string }
export function layers(p: number, options?: TreeOptions): [string, string, string, string]
export function oneTree(p: number, options?: TreeOptions): string
