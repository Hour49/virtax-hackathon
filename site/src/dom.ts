type Attrs = Record<string, string | number | undefined>
const NS = 'http://www.w3.org/2000/svg'
export function s<K extends keyof SVGElementTagNameMap>(tag: K, attrs: Attrs = {}, ...inside: (Node | string)[]): SVGElementTagNameMap[K] {
  const e = document.createElementNS(NS, tag); set(e, attrs); e.append(...inside); return e
}
export function set(e: Element, attrs: Attrs): void {
  for (const [k, v] of Object.entries(attrs)) if (v === undefined) e.removeAttribute(k); else { const t = typeof v === 'number' ? String(Math.round(v * 100) / 100) : v; if (e.getAttribute(k) !== t) e.setAttribute(k, t) }
}
export function say(e: Element, text: string): void { if (e.textContent !== text) e.textContent = text }
export function find<T extends Element>(selector: string, kind: { new (): T }): T {
  const e = document.querySelector(selector)
  if (!(e instanceof kind)) throw new Error(`${selector} is not on the page`)
  return e
}
/** Lines of a text that fit into a width, by the number of letters. */
export function wrap(text: string, letters: number): string[] {
  const lines: string[] = []
  for (const word of text.split(' ')) { const last = lines.at(-1); if (last !== undefined && last.length + word.length < letters) lines[lines.length - 1] = `${last} ${word}`; else lines.push(word) }
  return lines
}
