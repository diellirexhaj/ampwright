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

// Whose song it is, or what a tone of our own is for.
const by = (p) => (p.song ? `${p.artist}, ${p.year}` : p.about ?? '')
const fill = (label, choices) => {
  const select = make('select')
  select.setAttribute('aria-label', label)
  select.append(...choices.map(([id, name]) => new Option(name, id)))
  return select
}

export class Library {
  constructor(tones, base, { find, kinds, filters, found, list, panel, play }) {
    Object.assign(this, { tones, base, kinds, find, found, list, panel, play })
    this.songs = tones.list.filter((p) => p.song)
    this.others = tones.list.filter((p) => !p.song)
    const used = (list, what) => new Set(list.flatMap((p) => p[what] ?? []))
    const { styles = [], kinds: guitars = [] } = tones.engine
    const inSongs = used(this.songs, 'styles'), inOthers = used(this.others, 'guitars')
    this.style = fill('Style', [['', 'All styles'], ...styles.filter(([id]) => inSongs.has(id))])
    this.guitar = fill('Your guitar', [['', 'Any guitar'], ...guitars.filter(([id]) => inOthers.has(id))])
    this.order = fill('Order', Object.keys(ORDER).map((o) => [o, o]))
    filters.append(...(inSongs.size ? [this.style] : []), this.guitar, this.order)
    kinds.hidden = !inOthers.size
    for (const b of kinds.children) b.onclick = () => this.show(b.dataset.kind)
    this.style.onchange = this.guitar.onchange = this.order.onchange = find.oninput = () => this.search()
    this.show('songs')
  }

  // Either the songs, or the tones made for a kind of guitar.
  show(kind) {
    this.kind = kind
    for (const b of this.kinds.children) b.setAttribute('aria-checked', b.dataset.kind === kind)
    this.style.hidden = this.order.hidden = kind !== 'songs'
    this.guitar.hidden = kind === 'songs'
    this.find.placeholder = kind === 'songs' ? 'Song, band or player' : 'Riff, clean, blues'
    this.find.value = ''
    this.search()
  }

  search() {
    const songs = this.kind === 'songs', all = songs ? this.songs : this.others
    const wanted = songs ? this.style.value : this.guitar.value
    const fits = (p) => !wanted || (songs ? p.styles : p.guitars).includes(wanted)
    const hits = this.tones.find(this.find.value).filter((p) => p.song === songs && fits(p))
    if (songs) hits.sort(ORDER[this.order.value])
    const [one, many] = songs ? ['song', 'songs'] : ['tone', 'tones']
    this.found.textContent = hits.length ? `${hits.length} ${hits.length === 1 ? one : many}` : `Nothing found among ${all.length} ${many}. Try fewer words.`
    this.list.replaceChildren(...hits.map((p) => {
      const li = make('li'), b = make('button', undefined, { type: 'button' })
      const more = p.parts.length > 1 || songs ? (p.parts.length === 1 ? '1 tone' : `${p.parts.length} tones`) : ''
      b.append(make('b', p.title), make('small', more), make('span', by(p)))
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
    fact('How sure', song.song && SURE[part.confidence])
    fact('Pickup', part.pickup)
    fact('Tuning', part.tuning)
    fact('Tip', part.tips)
    this.panel.replaceChildren(...(amp === 'direct' ? [] : [picture]), make('h3', song.title), make('p', by(song), { className: 'who' }), parts, facts, ...(song.song ? [make('a', 'All settings of this song', { href: `${this.base}${song.key}/`, className: 'whole' })] : []))
    this.panel.style.paddingTop = amp === 'direct' ? '34px' : ''
    this.panel.scrollTop = 0
    this.sounding(this.on)
  }
}
