// The songs: search on the left, the tones of one song on the right.
import { SURE } from './tones.js'

const ORDER = {
  'By band': (a, b) => a.artist.localeCompare(b.artist) || a.year - b.year,
  'By title': (a, b) => a.title.localeCompare(b.title),
  'Oldest first': (a, b) => a.year - b.year,
  'Newest first': (a, b) => b.year - a.year,
  'Clean first': (a, b) => a.dirt - b.dirt,
  'Heavy first': (a, b) => b.dirt - a.dirt,
}
const make = (tag, text, more) => Object.assign(document.createElement(tag), text === undefined ? {} : { textContent: text }, more)

export class Library {
  constructor(tones, base, { find, filters, found, list, panel, play }) {
    Object.assign(this, { tones, base, find, found, list, panel, play })
    this.songs = tones.list.filter((p) => p.song)
    this.order = make('select')
    this.order.setAttribute('aria-label', 'Order')
    this.order.append(...Object.keys(ORDER).map((o) => new Option(o)))
    filters.append(this.order)
    this.order.onchange = find.oninput = () => this.search()
    this.search()
  }

  search() {
    const hits = this.tones.find(this.find.value).filter((p) => p.song).sort(ORDER[this.order.value])
    this.found.textContent = this.find.value.trim() ? (hits.length ? `${hits.length} ${hits.length === 1 ? 'song' : 'songs'}` : 'No song found. Try the band instead.') : `${this.songs.length} songs`
    this.list.replaceChildren(...hits.map((p) => {
      const li = make('li'), b = make('button', undefined, { type: 'button' })
      b.append(make('b', p.title), make('small', p.parts.length === 1 ? '1 tone' : `${p.parts.length} tones`), make('span', `${p.artist}, ${p.year}`))
      b.onclick = () => this.open(p, true)
      b.song = p
      li.append(b)
      return li
    }))
    this.list.scrollTop = 0
    this.#mark()
  }

  #mark() {
    for (const b of this.list.querySelectorAll('button')) b.song === this.song ? b.setAttribute('aria-current', true) : b.removeAttribute('aria-current')
  }

  open(song, chosen, part = song.parts[0]) {
    this.song = song
    this.part = part
    this.#mark()
    this.#draw()
    if (chosen) this.play(part)
  }

  // `on` says which tone sounds at the moment.
  sounding(part) {
    this.on = part
    for (const b of this.panel.querySelectorAll('.parts button')) {
      const now = b.tone === part
      b.setAttribute('aria-pressed', now)
      b.querySelector('use').setAttribute('href', now ? '#i-stop' : '#i-play')
    }
  }

  #draw() {
    const { song, part, tones } = this, { amp } = tones.things(part)
    const picture = make('img', undefined, { src: `${this.base}pictures/amp-${amp === 'direct' ? 'solid-state-clean' : amp}-s.webp`, alt: '', width: 900, height: 450 })
    const parts = make('div', undefined, { className: 'parts' })
    parts.append(...song.parts.map((p) => {
      const b = make('button', undefined, { type: 'button' })
      b.innerHTML = '<svg aria-hidden="true"><use href="#i-play"/></svg>'
      b.append(make('span', p.name))
      b.tone = p
      b.onclick = () => {
        if (this.on === p) return this.play(null)
        this.open(song, true, p)
        this.panel.querySelectorAll('.parts button')[song.parts.indexOf(p)].focus({ preventScroll: true })
      }
      return b
    }))
    const facts = make('dl')
    const fact = (k, v) => v && facts.append(make('dt', k), make('dd', v))
    fact('In Ampwright', tones.gear(part))
    fact('On the record', part.gear)
    fact('How sure', SURE[part.confidence])
    fact('Pickup', part.pickup)
    fact('Tuning', part.tuning)
    fact('Tip', part.tips)
    this.panel.replaceChildren(...(amp === 'direct' ? [] : [picture]), make('h3', song.title), make('p', `${song.artist}, ${song.year}`, { className: 'who' }), parts, facts)
    this.panel.style.paddingTop = amp === 'direct' ? '34px' : ''
    this.panel.scrollTop = 0
    this.sounding(this.on)
  }
}
