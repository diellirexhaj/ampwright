// The audio thread of the page: feeds the engine (crates/web) and reports what the strings do.
const STRINGS = 6
const VIEW = 17 // see StringBank::view
const SCOPE = 256
const LOOKS = 60 // per second

class Ampwright extends AudioWorkletProcessor {
  constructor({ processorOptions }) {
    super()
    this.x = new WebAssembly.Instance(new WebAssembly.Module(processorOptions.wasm), {}).exports
    this.stage = this.x.boot(sampleRate)
    this.numbers = processorOptions.numbers
    this.queue = []
    this.clock = 0
    this.nextLook = 0
    this.guitar = false
    this.energy = [0, 0]
    this.channel = 0
    this.take = null
    this.scope = new Float32Array(SCOPE)
    this.map()
    this.port.onmessage = ({ data }) => this.on(data)
  }

  // The memory of the engine moves when it grows.
  map() {
    const { x, stage } = this
    const at = (pointer, length) => new Float32Array(x.memory.buffer, pointer, length)
    this.buffer = x.memory.buffer
    this.settings = at(x.settings(stage), this.numbers)
    this.input = at(x.input(stage), 2048)
    this.left = at(x.left(stage), 2048)
    this.right = at(x.right(stage), 2048)
    this.view = at(x.view(stage), STRINGS * VIEW)
    this.meters = at(x.meters(stage), 3)
  }

  on(m) {
    const { x, stage } = this
    if (this.buffer !== x.memory.buffer) this.map()
    switch (m.type) {
      case 'settings': this.settings.set(m.numbers); x.apply(stage, m.gain); break
      case 'pluck':
        for (const p of m.plucks) this.queue.push({ ...p, at: this.clock + (p.after || 0) * sampleRate })
        this.queue.sort((a, b) => a.at - b.at)
        break
      case 'play': this.queue.length = 0; x.play(stage, m.phrase, m.lowest); break
      case 'halt': this.queue.length = 0; x.halt(stage); break
      case 'guitar': this.guitar = m.on; x.guitar(stage, m.on ? 1 : 0); break
      case 'trim': x.trim(stage, m.volts); break
      case 'record':
        if (m.on) this.take = { left: [], right: [], length: 0 }
        else this.hand()
        break
    }
  }

  hand() {
    const take = this.take
    this.take = null
    if (!take) return
    const join = (list) => {
      const all = new Float32Array(take.length)
      let at = 0
      for (const part of list) { all.set(part, at); at += part.length }
      return all
    }
    const left = join(take.left), right = join(take.right)
    this.port.postMessage({ type: 'take', left, right, rate: sampleRate }, [left.buffer, right.buffer])
  }

  // An interface with two inputs has the guitar on one of them only.
  listen(channels, n) {
    if (!channels || !channels.length) { this.input.fill(0, 0, n); return }
    if (channels.length > 1) {
      for (let c = 0; c < 2; c++) {
        let sum = 0
        for (let i = 0; i < n; i++) sum += channels[c][i] * channels[c][i]
        this.energy[c] = this.energy[c] * 0.998 + sum
      }
      const other = 1 - this.channel
      if (this.energy[other] > this.energy[this.channel] * 8) this.channel = other
    } else this.channel = 0
    this.input.set(channels[this.channel])
  }

  process(inputs, outputs) {
    const { x, stage } = this
    if (this.buffer !== x.memory.buffer) this.map()
    const out = outputs[0], n = out[0].length
    while (this.queue.length && this.queue[0].at < this.clock + n) {
      const p = this.queue.shift()
      if (p.stop) x.stop(stage, p.string)
      else x.pluck(stage, p.string, p.place, p.speed, p.fret, p.palm ? 1 : 0)
    }
    if (this.guitar) this.listen(inputs[0], n)
    x.render(stage, n)
    if (this.buffer !== x.memory.buffer) this.map()
    const left = this.left.subarray(0, n), right = this.right.subarray(0, n)
    out[0].set(left)
    if (out[1]) out[1].set(right)
    this.scope.copyWithin(0, n)
    this.scope.set(left.subarray(Math.max(0, n - SCOPE)), Math.max(0, SCOPE - n))
    if (this.take) {
      this.take.left.push(left.slice())
      this.take.right.push(right.slice())
      this.take.length += n
      if (this.take.length > sampleRate * 300) this.hand()
    }
    this.clock += n
    if (this.clock >= this.nextLook) {
      this.nextLook = this.clock + sampleRate / LOOKS
      x.look(stage)
      const look = new Float32Array(STRINGS * VIEW + 3 + SCOPE)
      look.set(this.view)
      look.set(this.meters, STRINGS * VIEW)
      look.set(this.scope, STRINGS * VIEW + 3)
      this.port.postMessage({ type: 'look', look }, [look.buffer])
    }
    return true
  }
}

registerProcessor('ampwright', Ampwright)
