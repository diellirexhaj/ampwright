// The amplifiers: photographs with knobs that turn, on top of the engine.
const KNOBS = ['gain', 'bass', 'middle', 'treble', 'presence', 'master']
const TEXT = {
  'brit-plexi': 'British rock of the late sixties. Play softly and it cleans up by itself.',
  'brit-800': 'British, early eighties. Tight, loud and biting.',
  'us-clean': 'American clean of the sixties. Clear and round.',
  'us-high-gain': 'Modern metal. Heavy lows and far more gain than you need.',
  'us-lead': 'Smooth lead sound that keeps singing.',
  'us-tweed': 'American, fifties. Warm, loose and the first to break up.',
  'brit-chime': 'Glassy highs that snarl when you push it.',
  'brit-loud-clean': 'Stays clean at any volume. Put a fuzz in front of it.',
  'solid-state-clean': 'No valves at all. Cold, fast and spotless.',
}

export class Rack {
  constructor(engine, places, base, { box, shelf, name, text, change }) {
    Object.assign(this, { engine, places, base, box, name, text, change })
    this.amps = engine.rack.map((amp) => ({ ...amp, tweaks: {} }))
    this.at = -1
    this.buttons = this.amps.map((amp, i) => {
      const b = document.createElement('button')
      b.type = 'button'
      b.setAttribute('role', 'radio')
      b.innerHTML = `<img src="${base}pictures/amp-${amp.id}-t.webp" width="300" height="150" alt="" loading="lazy"><span></span>`
      b.querySelector('span').textContent = amp.name
      b.onclick = () => this.show(i, true)
      return b
    })
    shelf.replaceChildren(...this.buttons)
    shelf.addEventListener('keydown', (e) => {
      const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key]
      if (!step) return
      e.preventDefault()
      this.show((this.at + step + this.amps.length) % this.amps.length, true)
      this.buttons[this.at].focus()
    })
  }

  get amp() { return this.amps[this.at] }

  value(knob) {
    const { amp } = this, name = `amp.${knob}`
    if (amp.tweaks[name] !== undefined) return amp.tweaks[name]
    const at = this.engine.names.indexOf(name)
    for (let i = 0; i < amp.chain.length; i += 2) if (amp.chain[i] === at) return amp.chain[i + 1]
    return this.engine.usual[at]
  }

  // What goes to the engine. The makeup keeps the volume while the gain turns.
  get settings() {
    const { amp } = this, gain = this.value('gain'), k = Math.min(9, Math.floor(gain)), m = [amp.makeup[1], ...amp.makeup.slice(1)]
    return { ...amp.tweaks, makeup_db: m[k] + (m[k + 1] - m[k]) * (gain - k) }
  }

  show(i, chosen) {
    if (i === this.at) return
    this.at = i
    const { amp } = this
    this.buttons.forEach((b, k) => { b.setAttribute('aria-checked', k === i); b.tabIndex = k === i ? 0 : -1 })
    this.name.textContent = amp.name
    this.text.textContent = TEXT[amp.id]
    const old = this.box.querySelector('.photo:not(.going)'), photo = document.createElement('div')
    photo.className = chosen ? 'photo coming' : 'photo'
    const picture = new Image(1800, 900)
    picture.alt = `${amp.name} amplifier with six knobs`
    picture.srcset = `${this.base}pictures/amp-${amp.id}-s.webp 900w, ${this.base}pictures/amp-${amp.id}.webp 1800w`
    picture.sizes = '(max-width: 720px) 720px, min(1320px, 100vw)'
    photo.append(picture, ...this.#knobs(amp))
    const turn = () => {
      if (this.amp !== amp) return
      this.box.append(photo)
      old?.classList.add('going')
      setTimeout(() => old?.remove(), 460)
    }
    chosen ? picture.decode().then(turn, turn) : turn()
    this.change(Boolean(chosen))
  }

  #knobs(amp) {
    const place = this.places[amp.id]
    if (!place) return []
    const [w, h] = place.cell, rows = place.knobs.length
    return place.knobs.map((k, row) => {
      const el = document.createElement('div'), out = document.createElement('output')
      el.className = 'knob'
      el.tabIndex = 0
      Object.entries({ role: 'slider', 'aria-label': k.id[0].toUpperCase() + k.id.slice(1), 'aria-valuemin': 0, 'aria-valuemax': 10 }).forEach((a) => el.setAttribute(...a))
      Object.assign(el.style, { left: `${k.x * 100}%`, top: `${k.y * 100}%`, width: `${w * 100}%`, height: `${h * 100}%`,
        backgroundImage: `url(${this.base}pictures/knobs-${amp.id}.webp)`, backgroundSize: `${place.frames * 100}% ${rows * 100}%`,
        clipPath: 'none' })
      el.append(out)
      const name = `amp.${k.id}`, usual = this.value(k.id)
      const draw = () => {
        const v = this.value(k.id), frame = Math.round((v / 10) * (place.frames - 1))
        el.style.backgroundPosition = `${(frame / (place.frames - 1)) * 100}% ${rows > 1 ? (row / (rows - 1)) * 100 : 0}%`
        el.setAttribute('aria-valuenow', v.toFixed(1))
        out.textContent = v.toFixed(1)
      }
      const set = (v) => { amp.tweaks[name] = Math.min(10, Math.max(0, v)); draw(); this.change(false, true) }
      let from = null
      el.addEventListener('pointerdown', (e) => {
        el.setPointerCapture(e.pointerId)
        from = { x: e.clientX, y: e.clientY, v: this.value(k.id) }
      })
      el.addEventListener('pointermove', (e) => {
        if (from) set(from.v + (from.y - e.clientY + (e.clientX - from.x)) / (e.shiftKey ? 120 : 24))
      })
      for (const type of ['pointerup', 'pointercancel']) el.addEventListener(type, () => { from = null })
      el.addEventListener('dblclick', () => set(usual))
      el.addEventListener('keydown', (e) => {
        const step = { ArrowUp: .5, ArrowRight: .5, ArrowDown: -.5, ArrowLeft: -.5, PageUp: 2, PageDown: -2, Home: -10, End: 10 }[e.key]
        if (!step) return
        e.preventDefault()
        set(this.value(k.id) + step)
      })
      draw()
      return el
    }).sort((a, b) => KNOBS.indexOf(a.ariaLabel?.toLowerCase()) - KNOBS.indexOf(b.ariaLabel?.toLowerCase()))
  }
}
