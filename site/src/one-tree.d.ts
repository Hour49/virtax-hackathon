export const BOX: readonly [number, number]
export type TreeOptions = { size?: number; words?: boolean; now?: number; shared?: 'next' | 'real'; okay?: boolean; name?: string; left?: number }
export type Spot = { x: number; y: number }
export function layers(p: number, options?: TreeOptions): [string, string, string, string]
export function oneTree(p: number, options?: TreeOptions): string
export function places(p: number, options?: Pick<TreeOptions, 'shared' | 'okay'>): { tip: Spot; phases: ({ n: number; name: string; above: boolean } & Spot)[]; others: Spot[]; fresh: Spot; trunk: Spot }
