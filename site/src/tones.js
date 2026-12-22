// The library: what a tone is made of, how dirty it is, and how it is found.

// How soon an amp starts to break up, from never (0) to at once.
const HEAT = {
  'us-tweed': 0.72, 'us-clean': 0.3, 'us-lead': 1.0, 'us-high-gain': 1.18, 'brit-chime': 0.62, 'brit-plexi': 0.74,
  'brit-800': 0.92, 'brit-loud-clean': 0.5, 'solid-state-clean': 0.12, direct: 0,
}
const PUSH = {
  'clean-boost': 0.08, 'treble-boost': 0.16, 'green-overdrive': 0.2, 'transparent-overdrive': 0.16, 'hard-distortion': 0.42,
  'round-fuzz': 0.42, 'big-fuzz': 0.52, 'octave-fuzz': 0.42,
}
export const SURE = {
  documented: 'Gear confirmed by the people who were there',
  reported: 'Gear as reported by the music press',
  estimated: 'Gear not known, tone estimated',
  'by-ear': 'A tone of our own',
}
const MIC = ['dynamic', 'dynamic', 'ribbon', 'condenser']

export class Tones {
  constructor(engine, list) {
    this.engine = engine
    this.list = list
    this.at = Object.fromEntries(engine.names.map((n, i) => [n, i]))
    for (const preset of list) {
      preset.parts.forEach((p) => {
        p.preset = preset
        p.dirt = this.dirt((name) => this.number(p, name))
      })
      preset.dirt = Math.max(...preset.parts.map((p) => p.dirt)) * 0.5 + (preset.parts.reduce((s, p) => s + p.dirt, 0) / preset.parts.length) * 0.5
      preset.words = fold([preset.title, preset.artist, preset.year, preset.about, ...preset.parts.flatMap((p) => [p.name, p.player, p.role, p.gear, p.pickup, p.tuning])].join(' '))
    }
  }

  number(part, name) {
    const at = this.at[name]
    for (let i = 0; i < part.chain.length; i += 2) if (part.chain[i] === at) return part.chain[i + 1]
    return this.engine.usual[at]
  }

  // 0 is glass, 1 is all the fire there is.
  dirt(number) {
    if (!number('amp.on')) return 0
    const amp = this.engine.amps[number('amp.model')][0]
    let d = HEAT[amp] * (0.12 + 0.088 * number('amp.gain'))
    if (number('drive.on')) d += PUSH[this.engine.drives[number('drive.model')][0]] * (0.45 + 0.055 * number('drive.drive'))
    return Math.min(1, d)
  }

  // What stands in the hall for this tone.
  things(part) {
    const n = (name) => this.number(part, name)
    return {
      amp: this.engine.amps[n('amp.model')][0], cab: this.engine.cabs[n('cab.model')][0],
      mic: MIC[n('cab.mic')], drive: n('drive.on') ? this.engine.drives[n('drive.model')][0] : null,
    }
  }

  gear(part) {
    const n = (name) => this.number(part, name)
    const list = [this.engine.amps[n('amp.model')][1], this.engine.cabs[n('cab.model')][1]]
    if (n('drive.on')) list.unshift(this.engine.drives[n('drive.model')][1])
    return list.join(', ')
  }

  find(words) {
    const wanted = fold(words).split(/\s+/).filter(Boolean)
    return this.list.filter((p) => wanted.every((w) => p.words.includes(w)))
  }

  byLink(hash) {
    const [key, id] = decodeURIComponent(hash).split('/:')
    const preset = this.list.find((p) => p.key === key)
    return preset && (preset.parts.find((p) => p.id === id) ?? preset.parts[0])
  }
  link(part) { return `#tone=${encodeURIComponent(`${part.preset.key}/:${part.id}`)}` }
}

export const fold = (s) => s.normalize('NFD').replace(/[\u0300-\u036f'’.]/g, '').toLowerCase()
