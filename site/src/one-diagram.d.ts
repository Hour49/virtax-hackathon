export type DiagramOptions = { narrow?: boolean; words?: boolean; okay?: boolean; name?: string; owner?: boolean }
export type Box = { x: number; y: number; w: number; h: number }
export function boxOf(narrow: boolean): [number, number]
export function oneDiagram(state: 'wish' | 'update', p: number, options?: DiagramOptions): string
export function spots(state: 'wish' | 'update', options?: { narrow?: boolean }): { you: { x: number; y: number }; app: Box; server: Box; test: Box; machine: Box; door: Box; database: { x: number; y: number }; copy: { x: number; y: number }; virtax: { x: number; y: number }; worlds: ({ name: string } & Box)[]; numbers: { x: number; y: number }[] }
