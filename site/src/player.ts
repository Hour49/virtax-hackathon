import { BEATS, LAST, clamp, momentAt, type Moment } from './story'

/** The one time line. Everything on the page is a function of `p`, so play, pause, step and drag are the same code. */
export class Player {
  p = 0
  playing = false
  /** The story began by itself: it goes on past the visitor's turns, until the visitor touches something. */
  auto = false
  /** Set when the visitor has taken their turn, so that the story goes on past it. */
  #passed = -1
  #last = 0
  #frame = 0
  #listeners: ((m: Moment) => void)[] = []
  readonly calm = matchMedia('(prefers-reduced-motion: reduce)')

  on(f: (m: Moment) => void): void { this.#listeners.push(f) }
  get moment(): Moment { return momentAt(this.p) }
  tell(): void { const m = this.moment; for (const f of this.#listeners) f(m) }
  get waiting(): boolean { const m = this.moment; return !!m.beat.turn && this.#passed < m.index && m.t > 0.88 }

  seek(p: number): void { this.p = clamp(p, 0, LAST); this.#passed = Math.min(this.#passed, Math.floor(this.p) - 1); this.tell() }
  /** To the finished picture of a beat, one further or one back. */
  step(by: 1 | -1): void {
    this.pause()
    const next = clamp(Math.floor(this.p) + by, 0, BEATS.length - 1)
    if (this.calm.matches) { this.seek(next + 0.92); return }
    this.seek(by > 0 ? next : next + 0.92)
    if (by > 0) this.play()
  }
  turn(): void { this.#passed = Math.floor(this.p); this.p = Math.floor(this.p) + 1; if (this.calm.matches) { this.seek(this.p + 0.92); return } this.play() }
  pause(): void { this.playing = false; cancelAnimationFrame(this.#frame); this.tell() }
  play(): void {
    if (this.p >= LAST - 0.01) this.p = 0
    if (this.waiting && !this.auto) { this.turn(); return }
    this.playing = true; this.#last = performance.now(); cancelAnimationFrame(this.#frame)
    const tick = (now: number): void => {
      if (!this.playing) return
      const before = momentAt(this.p), slow = this.auto && before.beat.turn && before.t > 0.8 ? 0.3 : 1, dt = Math.min(0.05, (now - this.#last) / 1000) * slow
      this.#last = now
      let p = this.p + dt / before.beat.seconds
      const stop = this.auto ? Infinity : before.index + (before.beat.turn && this.#passed < before.index ? 0.9 : 1)
      if (this.auto && before.beat.turn && p >= before.index + 1) this.#passed = before.index
      else if (!this.auto && before.beat.turn && this.#passed < before.index && p >= stop) { p = stop; this.playing = false }
      if (p >= LAST) { p = LAST; this.playing = false }
      this.p = p; this.tell()
      if (this.playing) this.#frame = requestAnimationFrame(tick)
    }
    this.#frame = requestAnimationFrame(tick); this.tell()
  }
}

/** A value that follows its target like a weight on a spring. It can be sent elsewhere at any moment. */
export class Follow {
  value: number; target: number; #speed = 0; #running = false; #last = 0
  constructor(value: number, private readonly changed: () => void, private readonly calm: MediaQueryList, private readonly stiff = 120) { this.value = this.target = value }
  to(target: number, atOnce = false): void {
    this.target = target
    if (atOnce || this.calm.matches) { this.value = target; this.#speed = 0; this.changed(); return }
    if (this.#running) return
    this.#running = true; this.#last = performance.now()
    const tick = (now: number): void => {
      const dt = Math.min(0.032, (now - this.#last) / 1000); this.#last = now
      this.#speed += (this.stiff * (this.target - this.value) - 2 * Math.sqrt(this.stiff) * this.#speed) * dt
      this.value += this.#speed * dt
      if (Math.abs(this.target - this.value) < 0.0005 && Math.abs(this.#speed) < 0.005) { this.value = this.target; this.#speed = 0; this.#running = false }
      this.changed()
      if (this.#running) requestAnimationFrame(tick)
    }
    requestAnimationFrame(tick)
  }
}
