import type { Whose } from './story'
import tokens from './tokens.json'
export const WHOSE: Record<Whose, string> = tokens.whose
export const SKY = tokens.grounds.sky, EARTH = tokens.grounds.earth, BAND = tokens.grounds['earth-3'], DEEP = '#191b37', BARK = '#4b3f63', ON_EARTH = tokens.grounds['on-earth'], QUIET = tokens.grounds['on-earth-quiet'], FAILED = tokens.ended['failed-on-earth']
export const LEAVES = ['#2f7a68', '#24614f', '#469480', '#38876f'] as const
