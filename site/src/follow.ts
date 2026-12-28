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
      // A frame's time can lie before the last one. Backwards the spring would run away, and the tree would show the end beside "Ask".
      const dt = Math.max(0, Math.min(0.032, (now - this.#last) / 1000)); this.#last = now
      this.#speed += (this.stiff * (this.target - this.value) - 2 * Math.sqrt(this.stiff) * this.#speed) * dt
      this.value += this.#speed * dt
      if (Math.abs(this.target - this.value) < 0.0005 && Math.abs(this.#speed) < 0.005) { this.value = this.target; this.#speed = 0; this.#running = false }
      this.changed()
      if (this.#running) requestAnimationFrame(tick)
    }
    requestAnimationFrame(tick)
  }
}
