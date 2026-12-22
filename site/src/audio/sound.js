// The amp as the page sees it: tones go in, strings are plucked, sound and pictures come out.
import workletUrl from './worklet.js?url'

export const STRINGS = 6
export const DRAWN = 16
export const VIEW = 17
const METERS = STRINGS * VIEW
const SCOPE = METERS + 3
const STANDARD = [40, 45, 50, 55, 59, 64]

export class Sound extends EventTarget {
  constructor(engine, base) {
    super()
    this.engine = engine
    this.base = base
    this.index = Object.fromEntries(engine.names.map((name, i) => [name, i]))
    this.look = new Float32Array(SCOPE + 256)
    this.tweaks = {}
    this.tone = null
    this.playing = false
    this.muted = false
    this.state = 'off'
    this.guitar = false
    this.level = 0
  }

  emit(type, detail) { this.dispatchEvent(new CustomEvent(type, { detail })) }

  // Everything that can happen before the first click.
  prepare() {
    this.wasm ??= fetch(`${this.base}engine.wasm`).then((r) => {
      if (!r.ok) throw new Error(`engine.wasm: ${r.status}`)
      return r.arrayBuffer()
    })
    this.wasm.catch(() => { this.wasm = null })
    return this.wasm
  }

  // Has to be called from a click or a key. Browsers allow no sound before that.
  start() {
    if (this.context) {
      if (this.context.state !== 'running') this.context.resume()
      return this.started
    }
    this.context = new AudioContext({ latencyHint: 'interactive' })
    this.context.resume()
    this.state = 'starting'
    this.emit('state')
    this.started = (async () => {
      const [wasm] = await Promise.all([this.prepare(), this.context.audioWorklet.addModule(workletUrl)])
      this.node = new AudioWorkletNode(this.context, 'ampwright', {
        numberOfInputs: 1, numberOfOutputs: 1, outputChannelCount: [2],
        processorOptions: { wasm, numbers: this.engine.names.length },
      })
      this.node.onprocessorerror = () => { this.state = 'failed'; this.emit('state') }
      this.node.port.onmessage = ({ data }) => this.#on(data)
      this.volume = new GainNode(this.context, { gain: this.muted ? 0 : 1 })
      this.node.connect(this.volume).connect(this.context.destination)
      this.state = 'on'
      this.#send()
      this.emit('state')
    })()
    this.started.catch((error) => {
      console.error(error)
      this.state = 'failed'
      this.context.close()
      this.context = null
      this.emit('state')
    })
    return this.started
  }

  #post(message) { this.node?.port.postMessage(message) }

  #on(data) {
    if (data.type === 'look') {
      this.look = data.look
      const out = data.look[METERS + 2]
      this.level = Math.max(out, this.level * 0.9)
    } else if (data.type === 'take') this.emit('take', data)
  }

  view(string) { return this.look.subarray(string * VIEW, (string + 1) * VIEW) }
  get raw() { return this.look[METERS] }
  get scope() { return this.look.subarray(SCOPE) }

  // ---- tones
  // `chain` holds only what differs from the usual settings: [position, number, ...].
  set(tone, tweaks = {}) {
    this.tone = tone
    this.tweaks = tweaks
    this.#send()
  }

  tweak(changes) {
    Object.assign(this.tweaks, changes)
    this.#send()
  }

  number(name) {
    if (this.tweaks[name] !== undefined) return this.tweaks[name]
    const at = this.index[name], chain = this.tone?.chain ?? []
    for (let i = 0; i < chain.length; i += 2) if (chain[i] === at) return chain[i + 1]
    return this.engine.usual[at]
  }

  #send() {
    if (!this.tone || !this.node || this.waiting) return
    this.waiting = true
    queueMicrotask(() => {
      this.waiting = false
      const numbers = Float32Array.from(this.engine.usual)
      const { chain } = this.tone
      for (let i = 0; i < chain.length; i += 2) numbers[chain[i]] = chain[i + 1]
      for (const [name, value] of Object.entries(this.tweaks)) numbers[this.index[name]] = value
      // Strings that are tuned lower are tuned lower in the hall too, so nothing has to be moved.
      this.#post({ type: 'settings', numbers, gain: this.engine.gains[this.tone.coil] ?? 0.3 })
    })
  }

  // ---- strings
  // Semitones between a string in standard tuning and in the tuning of the tone.
  tuned(string) { return (this.tone?.strings?.[string] ?? STANDARD[string]) - STANDARD[string] }

  pluck(plucks) {
    if (this.playing) this.halt()
    this.#post({
      type: 'pluck',
      plucks: plucks.map((p) => ({ place: 0.2, speed: 0.7, ...p, fret: (p.fret ?? 0) + this.tuned(p.string) })),
    })
    this.emit('pluck', plucks)
  }

  play(phrase = this.tone?.phrase ?? 0) {
    this.playing = true
    this.#post({ type: 'play', phrase, lowest: this.tone?.strings?.[0] ?? 40 })
    this.emit('play')
  }

  halt() {
    this.playing = false
    this.#post({ type: 'halt' })
    this.emit('play')
  }

  mute(muted) {
    this.muted = muted
    this.volume?.gain.setTargetAtTime(muted ? 0 : 1, this.context.currentTime, 0.02)
    this.emit('state')
  }

  // ---- a real guitar
  async listen(deviceId) {
    await this.start()
    const stream = await navigator.mediaDevices.getUserMedia({
      audio: {
        deviceId: deviceId ? { exact: deviceId } : undefined,
        echoCancellation: false, noiseSuppression: false, autoGainControl: false, channelCount: { ideal: 2 },
      },
    })
    this.unlisten(true)
    this.stream = stream
    this.source = new MediaStreamAudioSourceNode(this.context, { mediaStream: stream })
    this.source.connect(this.node)
    if (this.playing) this.halt()
    this.guitar = true
    this.#post({ type: 'guitar', on: true })
    stream.getAudioTracks()[0].addEventListener('ended', () => this.unlisten())
    this.emit('guitar')
  }

  unlisten(quiet) {
    this.source?.disconnect()
    this.stream?.getTracks().forEach((t) => t.stop())
    this.source = this.stream = null
    if (!this.guitar) return
    this.guitar = false
    this.#post({ type: 'guitar', on: false })
    if (!quiet) this.emit('guitar')
  }

  trim(volts) { this.#post({ type: 'trim', volts }) }
  record(on) { this.#post({ type: 'record', on }) }

  get delay() {
    if (!this.context) return 0
    return (this.context.baseLatency || 0) + (this.context.outputLatency || 0)
  }
}

// 24-bit WAV.
export function wav({ left, right, rate }) {
  const n = left.length, bytes = new DataView(new ArrayBuffer(44 + n * 6))
  const text = (at, s) => [...s].forEach((c, i) => bytes.setUint8(at + i, c.charCodeAt(0)))
  text(0, 'RIFF'); bytes.setUint32(4, 36 + n * 6, true); text(8, 'WAVEfmt ')
  bytes.setUint32(16, 16, true); bytes.setUint16(20, 1, true); bytes.setUint16(22, 2, true)
  bytes.setUint32(24, rate, true); bytes.setUint32(28, rate * 6, true); bytes.setUint16(32, 6, true)
  bytes.setUint16(34, 24, true); text(36, 'data'); bytes.setUint32(40, n * 6, true)
  let at = 44
  for (let i = 0; i < n; i++) {
    for (const x of [left[i], right[i]]) {
      const v = Math.round(Math.max(-1, Math.min(1, x)) * 8388607)
      bytes.setUint8(at, v & 255); bytes.setInt16(at + 1, v >> 8, true)
      at += 3
    }
  }
  return new Blob([bytes], { type: 'audio/wav' })
}
