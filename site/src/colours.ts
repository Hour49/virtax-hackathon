import type { Whose } from './story'
import tokens from './tokens.json'
export const WHOSE: Record<Whose, string> = tokens.whose
export const SKY = tokens.grounds.sky, EARTH = tokens.grounds.earth, BAND = tokens.grounds['earth-3'], DEEP = '#191b37', LINE = '#1b2340', ON_EARTH = tokens.grounds['on-earth'], QUIET = tokens.grounds['on-earth-quiet'], FAILED = tokens.ended['failed-on-earth']
/** The leaves of the app that everybody has. Under the ground that app stays white. */
export const LEAVES: string[] = tokens.leaves
