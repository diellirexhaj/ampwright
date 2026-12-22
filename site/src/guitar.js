// A visitor's own guitar, through the amp on the page.
import { wav } from './audio/sound.js'

export function guitar({ sound, engine, $, say, apply, extra }) {
  const coil = $('#coil'), plug = $('#plug'), live = $('.live'), advice = $('#advice'), input = $('#input'), record = $('#record')
  coil.append(...engine.coils.map((c) => new Option(c.label, c.id)))
  const mine = () => engine.coils.find((c) => c.id === coil.value)
  let peak = 0, until = 0, set = false
  const own = () => {
    const [kind, position, phase] = mine().source
    Object.assign(extra, { 'pickup.on': 1, 'pickup.source.kind': kind, 'pickup.source.position': position, 'pickup.source.out_of_phase': phase })
    apply()
  }
  const level = () => {
    peak = 0
    set = false
    until = performance.now() + 5000
    advice.textContent = 'Strum all strings hard for a few seconds.'
  }
  async function connect(device) {
    try {
      await sound.listen(device)
      own()
      const devices = (await navigator.mediaDevices.enumerateDevices()).filter((d) => d.kind === 'audioinput')
      const used = sound.stream.getAudioTracks()[0].getSettings().deviceId
      input.replaceChildren(...devices.map((d, i) => new Option(d.label || `Input ${i + 1}`, d.deviceId, false, d.deviceId === used)))
      live.hidden = false
      plug.querySelector('span').textContent = 'Unplug'
      level()
    } catch (error) {
      say(error.name === 'NotAllowedError' ? 'The browser was not allowed to listen. You can change that next to the address of this page.'
        : error.name === 'NotFoundError' ? 'No input found. Connect your interface and try again.' : 'The input could not be opened. Another program may be using it.', 9)
    }
  }
  plug.onclick = () => (sound.guitar ? sound.unlisten() : connect())
  input.onchange = () => connect(input.value)
  coil.onchange = () => { if (sound.guitar) { own(); level() } }
  $('#again').onclick = level
  sound.addEventListener('guitar', () => {
    if (sound.guitar) return
    live.hidden = true
    plug.querySelector('span').textContent = 'Plug in your guitar'
    for (const name of Object.keys(extra)) delete extra[name]
    $('#tune').value = 0
    $('#hold').setAttribute('aria-pressed', false)
    apply()
  })
  $('#tune').onchange = (e) => { extra.retune = +e.target.value; apply() }
  $('#hold').onclick = (e) => {
    const on = e.target.getAttribute('aria-pressed') !== 'true'
    e.target.setAttribute('aria-pressed', on)
    extra['sustain.on'] = on ? 1 : 0
    apply()
    if (on) say('Pick a single note and let it ring. It will not fade.')
  }
  record.onclick = () => {
    const on = record.getAttribute('aria-pressed') !== 'true'
    record.setAttribute('aria-pressed', on)
    record.textContent = on ? 'Stop recording' : 'Record a take'
    sound.record(on)
  }
  sound.addEventListener('take', ({ detail }) => {
    record.setAttribute('aria-pressed', false)
    record.textContent = 'Record a take'
    const a = $('#take')
    if (a.href) URL.revokeObjectURL(a.href)
    a.href = URL.createObjectURL(wav(detail))
    a.download = 'ampwright-take.wav'
    a.textContent = `Save the take, ${(detail.left.length / detail.rate).toFixed(0)} seconds`
    a.hidden = false
  })
  const meter = $('.level'), bar = $('i', meter)
  // Called for every picture.
  return () => {
    if (!sound.guitar) return
    const now = sound.raw, db = Math.max(-60, 20 * Math.log10(now + 1e-6))
    bar.style.transform = `scaleX(${1 + db / 60})`
    meter.setAttribute('aria-valuenow', Math.round(db))
    peak = Math.max(peak, now)
    if (set || performance.now() < until) return
    if (peak < 0.004) { advice.textContent = 'Nothing heard yet. Check the cable, the input above and the gain of your interface.'; until = performance.now() + 2500; return }
    set = true
    sound.trim(mine().volts / peak)
    const ms = Math.round(sound.delay * 1000)
    advice.textContent = peak > 0.98 ? 'Too hot: turn the gain of your interface down and set the level again.'
      : `Level set. Play. ${ms > 25 ? `The browser adds about ${ms} ms of delay, which you will feel. The app is quicker.` : ''}`
  }
}
