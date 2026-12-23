// Makes a page for every song and every band with several songs, a list of all of them, and the
// sitemap. Runs after `vite build` and needs `songs.json` from `cargo xtask site-data`.
import { cpSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'

const HOME = 'https://diellirexhaj.github.io/ampwright/'
const AUTHOR = 'https://diellirexhaj.pages.dev/'
const CODE = 'https://github.com/diellirexhaj/ampwright'
// The day the tones or these pages last changed. Search engines read it from the sitemap.
const UPDATED = '2026-12-23'
const KNOBS = ['Gain', 'Bass', 'Middle', 'Treble', 'Presence', 'Master']

const here = import.meta.dirname, out = join(here, 'dist')
const songs = JSON.parse(readFileSync(join(here, 'songs.json'), 'utf8'))
const engine = JSON.parse(readFileSync(join(here, 'public/data/engine.json'), 'utf8'))
const styles = Object.fromEntries(engine.styles)
const main = readFileSync(join(out, 'index.html'), 'utf8').match(/href="\.\/(assets\/[^"]+\.css)"/)[1]
const symbols = readFileSync(join(out, 'index.html'), 'utf8').match(/<svg width="0"[\s\S]*?<\/svg>/)[0]

// What each of our amps is a model of, in words that players use for a real one.
const REAL = {
  'us-tweed': 'a tweed amp of the fifties, like a Fender Bassman',
  'us-clean': 'a clean American amp of the sixties, like a blackface Fender',
  'us-lead': 'an American lead amp with several gain stages, like a Mesa/Boogie Mark',
  'us-high-gain': 'a modern high-gain amp, like a Mesa/Boogie Rectifier or a 5150',
  'brit-chime': 'a chiming British amp of the sixties, like a Vox AC30',
  'brit-plexi': 'a loud British amp of the late sixties, like a Marshall Plexi',
  'brit-800': 'a British master volume amp of the eighties, like a Marshall JCM800',
  'brit-loud-clean': 'a loud and clean British amp of the seventies, like a Hiwatt',
  'solid-state-clean': 'a clean transistor amp, like a Roland JC-120',
  direct: 'no amp: the guitar goes straight into the mixing desk',
}
const SURE = {
  documented: 'Confirmed. The player, producer or engineer described the gear.',
  reported: 'Reported. Magazines or gear articles name the gear.',
  estimated: 'Estimated. A guess from the era and the player’s usual gear.',
  'by-ear': 'Set by ear.',
}

const esc = (s) => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;')
const list = (words) => (words.length < 2 ? words.join('') : `${words.slice(0, -1).join(', ')} and ${words.at(-1)}`)
const NUMBERS = ['no', 'one', 'two', 'three', 'four', 'five', 'six', 'seven', 'eight', 'nine', 'ten', 'eleven', 'twelve']
const count = (n, one, many = `${one}s`) => `${NUMBERS[n] ?? n} ${n === 1 ? one : many}`
const capital = (s) => s[0].toUpperCase() + s.slice(1)
const capitalIf = (yes, s) => (yes ? capital(s) : s)
const unique = (all) => [...new Set(all.filter(Boolean))]
const fold = (s) => s.normalize('NFD').replace(/[\u0300-\u036f]/g, '')
const sorted = (all, by) => [...all].sort((a, b) => fold(by(a)).localeCompare(fold(by(b)), 'en'))
const tuned = (t, capo) => [t, capo ? `capo at fret ${capo}` : ''].filter(Boolean).join(', ')
// The most common ones first.
const ranked = (all) => {
  const n = new Map()
  for (const x of all) n.set(x, (n.get(x) ?? 0) + 1)
  return [...n].sort((a, b) => b[1] - a[1]).map(([x]) => x)
}
// Cuts at a word, for descriptions that search engines show in about 155 letters.
const short = (s, most) => (s.length <= most ? s : `${s.slice(0, s.lastIndexOf(' ', most - 1)).replace(/[,;:.]$/, '')}…`)

// ---- bands, by folder: "Tom Petty" and "Tom Petty and the Heartbreakers" share one
const bands = new Map()
for (const s of songs) {
  s.folder = s.key.split('/')[1]
  if (!bands.has(s.folder)) bands.set(s.folder, { folder: s.folder, songs: [] })
  bands.get(s.folder).songs.push(s)
}
for (const b of bands.values()) {
  b.songs.sort((x, y) => x.year - y.year || x.title.localeCompare(y.title))
  b.name = b.songs.map((s) => s.artist).sort((x, y) => x.length - y.length)[0]
  b.page = b.songs.length > 1
}

function write(path, html) {
  const file = join(out, path, 'index.html')
  mkdirSync(dirname(file), { recursive: true })
  writeFileSync(file, html)
}

const crumbsData = (trail) => ({
  '@type': 'BreadcrumbList',
  itemListElement: trail.map(([name, path], i) => ({ '@type': 'ListItem', position: i + 1, name, item: HOME + path })),
})
const PERSON = { '@type': 'Person', '@id': `${AUTHOR}#person`, name: 'Dielli Rexhaj', url: AUTHOR }

// `trail` leads from the start page to this one, as [name, path].
function page({ path, title, description, trail, body, about }) {
  const up = '../'.repeat(path.split('/').filter(Boolean).length)
  const data = {
    '@context': 'https://schema.org',
    '@graph': [
      { '@type': 'WebPage', '@id': HOME + path, url: HOME + path, name: title, description, dateModified: UPDATED, author: PERSON, isPartOf: { '@id': `${HOME}#app` }, ...(about && { about }) },
      crumbsData(trail),
    ],
  }
  write(path, `<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
  <title>${esc(title)}</title>
  <meta name="description" content="${esc(description)}">
  <meta name="author" content="Dielli Rexhaj">
  <meta name="theme-color" content="#000000">
  <link rel="canonical" href="${HOME}${path}">
  <meta property="og:type" content="website">
  <meta property="og:url" content="${HOME}${path}">
  <meta property="og:title" content="${esc(title)}">
  <meta property="og:description" content="${esc(description)}">
  <meta property="og:image" content="${HOME}pictures/share.jpg">
  <meta name="twitter:card" content="summary_large_image">
  <link rel="icon" href="${up}icon.svg" type="image/svg+xml">
  <link rel="stylesheet" href="${up}${main}">
  <link rel="stylesheet" href="${up}assets/pages.css?${UPDATED}">
  <script type="application/ld+json">${JSON.stringify(data).replace(/</g, '\\u003c')}</script>
</head>
<body class="sheet">
  ${symbols}
  <a class="skip" href="#content">Skip to the content</a>
  <header class="top">
    <a class="mark" href="${up}"><img src="${up}icon.svg" alt="" width="26" height="26">Ampwright</a>
    <nav aria-label="Site"><a href="${up}songs/">All songs</a><a href="${up}#amps">Amplifiers</a></nav>
    <a class="open" href="${CODE}"><svg aria-hidden="true"><use href="#i-open"/></svg>Open source</a>
  </header>
  <main id="content">
    <nav class="trail" aria-label="You are here"><ol>${trail.map(([name, to], i) => `<li>${i === trail.length - 1 ? `<span aria-current="page">${esc(name)}</span>` : `<a href="${up}${to}">${esc(name)}</a>`}</li>`).join('')}</ol></nav>
${body(up)}
    <section class="get">
      <h2>Play these tones for free</h2>
      <p>Ampwright is a free guitar amp simulator for Windows, macOS and Linux, as an app and as a VST3 and CLAP plugin. It has tones for ${songs.length} songs, and it is open source.</p>
      <div class="actions"><a class="button" href="${CODE}/releases/latest">Download</a><a class="button line" href="${up}">See Ampwright</a></div>
    </section>
  </main>
  <footer>
    <a class="open" href="${CODE}"><svg aria-hidden="true"><use href="#i-open"/></svg>Open source, MIT licence</a>
    <p>Created by <a href="${AUTHOR}">Dielli Rexhaj</a>, 2026</p>
    <p class="note">The amps, pedals and speakers are our own models of common circuits. Names of songs, bands and gear belong to their owners, who have nothing to do with Ampwright.</p>
  </footer>
</body>
</html>
`)
}

// ---- one song
const heading = (s) => `${s.title} by ${s.artist}`
const link = (up, s, who) => `<li><a href="${up}${s.key}/">${esc(s.title)}</a><span>${who ? `${esc(s.artist)}, ` : ''}${s.year}</span></li>`
// "guitarworld.com: how to get brian mays red special tones", from the address of the article.
function source(url) {
  const { hostname, pathname } = new URL(url), host = hostname.replace(/^www\./, '')
  let last = pathname.split('/').filter(Boolean).at(-1) ?? ''
  try { last = decodeURIComponent(last) } catch {}
  const words = last.replace(/\.\w{2,5}$/, '').split(/[-_+]+/).filter((w) => !/^\d{4,}$/.test(w))
  return words.length > 1 ? `${host}: ${short(words.join(' '), 60)}` : host
}

function dial(name, value) {
  return `<li><i style="--at:${value}" aria-hidden="true"></i><b>${value}</b><span>${name}</span></li>`
}

function part(p, s, up) {
  const facts = []
  const fact = (k, v) => v && facts.push(`<div><dt>${k}</dt><dd>${v}</dd></div>`)
  fact('On the record', p.gear && esc(p.gear))
  fact('How sure', SURE[p.confidence])
  fact('Pickup', esc(p.pickup))
  if (tuned(p.tuning, p.capo) !== tuned(s.tuning, s.capo)) fact('Tuning', esc(tuned(p.tuning, p.capo)))
  for (const [what, which, knobs] of p.devices) fact(esc(what), `${which ? `${esc(which)}: ` : ''}${capitalIf(!which, knobs.map(([k, v]) => `${esc(k).toLowerCase().replace(/ hz$/, ' Hz')} ${esc(what === 'Cabinet' ? v.toLowerCase() : v)}`).join(', '))}`)
  fact('Tip', p.tips && esc(p.tips))
  fact('Sources', p.sources.map((url) => `<a href="${esc(url)}">${esc(source(url))}</a>`).join('<br>'))
  return `
    <section class="part" id="${esc(p.id)}">
      <h2>${esc(p.name)}</h2>
      <p class="who">${esc([p.role, p.player].filter(Boolean).join(', '))}</p>
      <div class="panel">
        <p><b>${esc(p.amp_name)}</b><span>${capital(REAL[p.amp])}</span></p>
        <ul class="dials">${p.knobs.map((v, i) => dial(KNOBS[i], v)).join('')}</ul>
        <a class="button" href="${up}#tone=${encodeURIComponent(`${s.key}/:${p.id}`)}"><svg aria-hidden="true"><use href="#i-play"/></svg>Hear this tone</a>
      </div>
      <dl class="needs">${facts.join('')}</dl>
    </section>`
}

function summary(s) {
  const n = s.parts.length, say = []
  say.push(n === 1
    ? `Here are the amp settings that Ampwright uses for the guitar on <em>${esc(s.title)}</em>.`
    : `Ampwright has ${count(n, 'tone')} for <em>${esc(s.title)}</em>, one for each guitar part, in the order you hear them.`)
  const players = unique(s.parts.map((p) => p.player))
  const known = s.parts.filter((p) => p.player).length
  if (known === n) say.push(`${n === 1 ? 'It is' : 'They are'} played by ${esc(list(players))}.`)
  else if (known && players.length === 1) say.push(`${capital(NUMBERS[known] ?? String(known))} of them ${known === 1 ? 'is' : 'are'} played by ${esc(players[0])}; for the rest we found no name.`)
  const tuning = tuned(s.tuning, s.capo)
  if (tuning) say.push(`The guitar is in ${esc(tuning)}${unique(s.parts.map((p) => tuned(p.tuning, p.capo))).length > 1 ? ', except where a part says something else' : ''}.`)
  const amps = ranked(s.parts.map((p) => p.amp))
  say.push(amps.length === 1 && amps[0] === 'direct'
    ? 'It needs no amp, because the guitar goes straight into the mixing desk.'
    : `The ${amps.length === 1 ? 'amp is' : 'main amp is'} ${amps[0] === 'direct' ? REAL[amps[1]] : REAL[amps[0]]}.`)
  return say.join(' ')
}

const byStyle = Object.groupBy(songs.flatMap((s) => s.styles.map((id) => [id, s])), ([id]) => id)

// Songs of the same style by other bands, the closest years first.
function similar(s) {
  const near = unique(s.styles.flatMap((id) => byStyle[id].map(([, o]) => o))).filter((o) => o.folder !== s.folder)
  const shared = (o) => o.styles.filter((id) => s.styles.includes(id)).length
  near.sort((a, b) => shared(b) - shared(a) || Math.abs(a.year - s.year) - Math.abs(b.year - s.year) || a.key.localeCompare(b.key))
  const seen = new Set()
  return near.filter((o) => !seen.has(o.folder) && seen.add(o.folder)).slice(0, 8)
}

for (const s of songs) {
  const band = bands.get(s.folder), n = s.parts.length
  const others = band.songs.filter((o) => o !== s), like = similar(s)
  const names = s.parts.map((p) => p.name.toLowerCase())
  page({
    path: `${s.key}/`,
    title: heading(s).length > 38 ? `${heading(s)}: amp settings` : `${heading(s)}: amp settings and guitar tone`,
    description: short(`Amp settings for ${heading(s)}${n > 1 ? `, for all ${NUMBERS[n] ?? n} guitar parts` : ''}: gain, EQ, pickup, pedals and tuning. ${capital(list(names))}. Hear them free.`, 158),
    about: { '@type': 'MusicRecording', name: s.title, byArtist: { '@type': 'MusicGroup', name: s.artist } },
    trail: [['Ampwright', ''], ['All songs', 'songs/'], ...(band.page ? [[band.name, `songs/${s.folder}/`]] : []), [s.title, `${s.key}/`]],
    body: (up) => `
    <div class="intro">
      <h1>${esc(s.title)}: amp settings and guitar tone</h1>
      <p class="who">${band.page ? `<a href="../">${esc(s.artist)}</a>` : esc(s.artist)}, ${s.year}</p>
      <p class="lead">${summary(s)}</p>
    </div>
    <div class="table" tabindex="0" role="region" aria-label="All settings at a glance">
      <table>
        <thead><tr><th scope="col">${n > 1 ? 'Guitar part' : 'Guitar'}</th><th scope="col">Amp</th>${KNOBS.map((k) => `<th scope="col">${k}</th>`).join('')}</tr></thead>
        <tbody>${s.parts.map((p) => `<tr><th scope="row"><a href="#${esc(p.id)}">${esc(p.name)}</a></th><td>${esc(p.amp_name)}</td>${p.knobs.map((v) => `<td>${v}</td>`).join('')}</tr>`).join('')}</tbody>
      </table>
    </div>
    <p class="under">All knobs go from 0 to 10.</p>
${s.parts.map((p) => part(p, s, up)).join('\n')}
    <section class="prose">
      <h2>Using these settings on your own amp</h2>
      <p>The numbers belong to the amps in Ampwright. On a real amp of the same kind they are a starting point: set the tone knobs first, then turn up the gain until it breaks up as much as on the record. Amps differ, so trust your ears more than the numbers.</p>
      <p>We chose the settings from published information about the gear and checked them by measurement. We have not compared them with the record by ear. Do you know better? <a href="${CODE}/blob/main/docs/TONES.md">Send a better tone</a>.</p>
    </section>
    <section class="more">
      ${others.length ? `<div><h2>More from ${esc(band.name)}</h2><ul>${others.slice(0, 12).map((o) => link(up, o)).join('')}</ul>${others.length > 12 ? `<p><a href="../">All ${band.songs.length} songs</a></p>` : ''}</div>` : ''}
      ${like.length ? `<div><h2>Similar in style</h2><ul>${like.map((o) => link(up, o, true)).join('')}</ul></div>` : ''}
    </section>`,
  })
}

// ---- one band
for (const b of bands.values()) {
  if (!b.page) continue
  const parts = b.songs.flatMap((s) => s.parts), n = b.songs.length
  const amps = ranked(parts.map((p) => p.amp)).filter((a) => a !== 'direct'), tunings = ranked(b.songs.map((s) => s.tuning).filter(Boolean))
  const players = ranked(parts.map((p) => p.player).filter(Boolean)).slice(0, 4)
  const titles = b.songs.map((s) => s.title)
  page({
    path: `songs/${b.folder}/`,
    title: `${b.name} amp settings and guitar tones: ${n} songs`,
    description: short(`Amp settings for ${n} songs by ${b.name}, with a tone for each of ${parts.length} guitar parts: ${list(titles.slice(0, 6))}${n > 6 ? ' and more' : ''}.`, 158),
    about: { '@type': 'MusicGroup', name: b.name },
    trail: [['Ampwright', ''], ['All songs', 'songs/'], [b.name, `songs/${b.folder}/`]],
    body: (up) => `
    <div class="intro">
      <h1>${esc(b.name)}: amp settings and guitar tones</h1>
      <p class="lead">${[
        `${capital(count(n, 'song'))} with ${count(parts.length, 'guitar part')} in all, each with its own tone.`,
        amps.length ? `The amp used most is ${REAL[amps[0]]}.` : '',
        tunings.length === 1 ? `All are in ${esc(tunings[0])}.` : tunings.length ? `The most common tuning is ${esc(tunings[0])}; other songs are in ${esc(tunings.length > 4 ? `${tunings.slice(1, 4).join(', ')} and other tunings` : list(tunings.slice(1)))}.` : '',
        players.length ? `Players: ${esc(list(players))}.` : '',
      ].filter(Boolean).join(' ')}</p>
    </div>
    <div class="table" tabindex="0" role="region" aria-label="Songs by ${esc(b.name)}">
      <table class="words">
        <thead><tr><th scope="col">Song</th><th scope="col">Year</th><th scope="col">Tuning</th><th scope="col">Main amp</th><th scope="col">Gain</th><th scope="col">Tones</th></tr></thead>
        <tbody>${b.songs.map((s) => {
          const top = ranked(s.parts.map((p) => p.amp_name))[0], gains = s.parts.map((p) => p.knobs[0]), low = Math.min(...gains), high = Math.max(...gains)
          return `<tr><th scope="row"><a href="${up}${s.key}/">${esc(s.title)}</a></th><td>${s.year}</td><td>${esc(tuned(s.tuning, s.capo))}</td><td>${esc(top)}</td><td>${low === high ? low : `${low} to ${high}`}</td><td>${s.parts.length}</td></tr>`
        }).join('')}</tbody>
      </table>
    </div>`,
  })
}

// ---- all songs
{
  const all = sorted(bands.values(), (b) => b.name), n = songs.reduce((sum, s) => sum + s.parts.length, 0)
  page({
    path: 'songs/',
    title: `Amp settings for ${songs.length} songs, sorted by band`,
    description: `Guitar amp settings for ${songs.length} songs by ${bands.size} bands and players, from Queen to Metallica: gain, EQ, pickup, pedals and tuning for every guitar part.`,
    trail: [['Ampwright', ''], ['All songs', 'songs/']],
    body: (up) => `
    <div class="intro">
      <h1>Amp settings for ${songs.length} songs</h1>
      <p class="lead">Every song has a tone for each of its guitar parts, ${n.toLocaleString('en')} in all, with the gear that was used and where we know it from. Looking for a style or a kind of guitar? <a href="${up}#tones">Search and listen</a> on the start page.</p>
    </div>
    <section class="all">${all.map((b) => `<div><h2>${b.page ? `<a href="${up}songs/${b.folder}/">${esc(b.name)}</a>` : esc(b.name)}</h2><ul>${b.songs.map((s) => link(up, s)).join('')}</ul></div>`).join('')}</section>`,
  })
}

// ---- what search engines should read
const paths = ['', 'songs/', ...[...bands.values()].filter((b) => b.page).map((b) => `songs/${b.folder}/`), ...songs.map((s) => `${s.key}/`)]
writeFileSync(join(out, 'sitemap.xml'), `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
${paths.map((p) => `  <url><loc>${HOME}${p}</loc><lastmod>${UPDATED}</lastmod></url>`).join('\n')}
</urlset>
`)
cpSync(join(here, 'src/pages.css'), join(out, 'assets/pages.css'))
console.log(`${songs.length} songs, ${[...bands.values()].filter((b) => b.page).length} bands, ${paths.length} pages in the sitemap`)
