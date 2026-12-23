import '@fontsource-variable/inter/index.css'
import './style.css'
import { Sound } from './audio/sound.js'
import { Tones } from './tones.js'
import { Rack } from './rack.js'
import { Library } from './library.js'
import { guitar } from './guitar.js'

const $ = (q, from = document) => from.querySelector(q)
const $$ = (q, from = document) => [...from.querySelectorAll(q)]
const BASE = import.meta.env.BASE_URL
const FIRST = 'songs/queen/bohemian-rhapsody'
document.documentElement.classList.add('js')

// ---- things that need no sound
{
  const seen = new IntersectionObserver((entries) => entries.forEach((e) => {
    if (!e.isIntersecting) return
    e.target.classList.add('seen')
    seen.unobserve(e.target)
  }), { rootMargin: '0px 0px -8% 0px' })
  $$('.reveal').forEach((el) => seen.observe(el))
  const bar = $('.bar')
  new IntersectionObserver(([e]) => {
    const on = !e.isIntersecting
    bar.classList.toggle('on', on)
    bar.toggleAttribute('aria-hidden', !on)
  }, { rootMargin: '-90px 0px 0px' }).observe($('#hero'))
  const platform = (navigator.userAgentData?.platform || navigator.platform || '').toLowerCase()
  const system = /android|iphone|ipad/i.test(navigator.userAgent) ? null : /win/.test(platform) ? 'Windows' : /mac/.test(platform) ? 'macOS' : /linux/.test(platform) ? 'Linux' : null
  if (system) $$('[data-get]').forEach((a) => { a.textContent = `Download for ${system}` })
}
let quiet
function say(text, seconds = 5) {
  const p = $('#say')
  p.textContent = text
  p.classList.add('on')
  clearTimeout(quiet)
  quiet = setTimeout(() => p.classList.remove('on'), seconds * 1000)
}

// ---- the engine and what it can play
const load = (name) => fetch(`${BASE}${name}.json`).then((r) => { if (!r.ok) throw new Error(name); return r.json() })
const [engine, list, places] = await Promise.all([load('data/engine'), load('data/tones'), load('pictures/knobs')])
const sound = new Sound(engine, BASE), tones = new Tones(engine, list)
$$('[data-count=songs]').forEach((el) => { el.textContent = engine.songs })
$$('[data-count=parts]').forEach((el) => { el.textContent = `${list.filter((p) => p.song).reduce((n, p) => n + p.parts.length, 0).toLocaleString('en')} tones` })

// Either the amp of the first half of the page sounds, or a tone of a song.
let source = 'rack', phrase = 1, part = null
const extra = {}                            // what belongs to the visitor's guitar
function apply() {
  if (source === 'rack') sound.set({ chain: rack.amp.chain, coil: 'humbucker-bridge', strings: null, phrase }, { ...rack.settings, ...extra })
  else sound.set(part, { ...extra })
}
const phrases = $$('[data-phrase]')
function choose(n) {
  phrase = n
  phrases.forEach((b) => b.setAttribute('aria-checked', +b.dataset.phrase === n))
}
phrases.forEach((b) => { b.onclick = () => { choose(+b.dataset.phrase); perform() } })

async function start() {
  sound.start()
  await sound.started
}
async function perform(from = 'rack') {
  source = from
  apply()
  await start()
  if (!sound.guitar) sound.play(from === 'rack' ? phrase : part.phrase)
  tell()
}
const rack = new Rack(engine, places, BASE, {
  box: $('#amp'), shelf: $('.rack'), name: $('#amp-name'), text: $('#amp-text'),
  change: (chosen, turned) => {
    if (chosen) { choose(rack.amp.phrase); perform() } else if (turned && source !== 'rack') { source = 'rack'; if (sound.playing) perform(); else apply() } else if (turned) apply()
  },
})
rack.show(0)
choose(rack.amp.phrase)
apply()

const library = new Library(tones, BASE, {
  find: $('#find'), kinds: $('#kinds'), filters: $('.filters'), found: $('#found'), list: $('#songs'), panel: $('#tone'),
  play: (p) => {
    if (!p) { sound.halt(); return }
    part = p
    history.replaceState(null, '', tones.link(p))
    perform('song')
  },
})
{
  const wanted = location.hash.startsWith('#tone=') && tones.byLink(location.hash.slice(6))
  part = wanted || (list.find((p) => p.key === FIRST) ?? library.songs[0]).parts[0]
  if (!part.preset.song) library.show('guitars')
  library.open(part.preset, false, part)
  if (wanted) $('.browser').scrollIntoView()
}

// ---- playing and stopping
const toggle = () => (sound.playing && source === 'rack' ? sound.halt() : perform())
$('#play').onclick = toggle
$('#listen').onclick = () => {
  $('#amps').scrollIntoView()
  if (!sound.playing) perform()
}
$('#stop').onclick = () => (sound.guitar ? sound.unlisten() : sound.halt())
function tell() {
  const on = sound.playing || sound.guitar, here = on && source === 'rack'
  $('#play span').textContent = sound.playing && here ? 'Stop' : 'Play'
  $('#play use').setAttribute('href', sound.playing && here ? '#i-stop' : '#i-play')
  $('.now').hidden = !on
  $('#now').textContent = source === 'rack' ? rack.amp.name : `${part.preset.title}, ${part.name}`
  library.sounding(on && source === 'song' ? part : null)
}
for (const type of ['play', 'guitar', 'state']) sound.addEventListener(type, tell)
sound.addEventListener('state', () => {
  if (sound.state === 'failed') say('The sound could not start. Reload the page, or try another browser.', 9)
})
addEventListener('keydown', (e) => {
  if (e.key !== ' ' || e.repeat || e.target.closest?.('button, a, input, select, .knob')) return
  e.preventDefault()
  sound.playing ? sound.halt() : perform(source)
})
// Some phones allow sound only once the finger has left the screen.
addEventListener('pointerup', () => { if (sound.context && sound.context.state !== 'running') sound.start() })

const measure = guitar({ sound, engine, $, say, apply, extra })
const lamp = $('.now')
function tick() {
  if (sound.playing || sound.guitar) lamp.style.setProperty('--loud', Math.min(1, sound.level * 2.2).toFixed(2))
  measure()
  requestAnimationFrame(tick)
}
requestAnimationFrame(tick)
'requestIdleCallback' in window ? requestIdleCallback(() => sound.prepare()) : setTimeout(() => sound.prepare(), 800)
if (import.meta.env.DEV) Object.assign(window, { sound, tones, rack, library })
