import { lang } from './i18n.svelte'

/** Browsers keep a page silent until someone touches it, and an iPad may do so again after another
 *  app was in front. The Windows app is allowed to make sound from the start. */
export const sound = $state({ ready: false })

let audio = open()
let spoken = false

function open() {
  if (!('AudioContext' in window)) {
    sound.ready = true // not every browser has a bell, and then there is nothing to switch on
    return
  }
  const made = new AudioContext()
  made.onstatechange = () => (sound.ready = audio?.state === 'running')
  return made
}

function resume() {
  if (audio && audio.state !== 'running') void audio.resume().catch(() => {})
}

function touched() {
  if (audio?.state === 'interrupted') {
    void audio.close().catch(() => {}) // an iPad may never let go of this one
    audio = open()
  }
  resume()
  if (!spoken) window.speechSynthesis?.speak(new SpeechSynthesisUtterance('')) // speech waits for a touch of its own
  spoken = true
}

for (const touch of ['click', 'keydown']) addEventListener(touch, touched)
document.addEventListener('visibilitychange', () => document.hidden || resume())

/** Two soft notes, like the bell at a shop counter. */
export function chime() {
  if (!audio) return
  resume()
  for (const [i, pitch] of [784, 587].entries()) {
    const at = audio.currentTime + i * 0.18
    const tone = audio.createOscillator()
    const volume = audio.createGain()
    tone.frequency.value = pitch
    volume.gain.setValueAtTime(0, at)
    volume.gain.linearRampToValueAtTime(0.18, at + 0.02)
    volume.gain.exponentialRampToValueAtTime(0.001, at + 0.6)
    tone.connect(volume).connect(audio.destination)
    tone.start(at)
    tone.stop(at + 0.6)
  }
}

/** Somebody may write in another language than the one this screen is in. */
export function say(text: string) {
  if (!('speechSynthesis' in window)) return
  const line = new SpeechSynthesisUtterance(text)
  line.lang = /[가-힣]/.test(text) || (lang.code === 'ko' && !/[a-z]/i.test(text)) ? 'ko-KR' : 'en-US'
  speechSynthesis.speak(line)
}
