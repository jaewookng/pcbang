import { lang } from './i18n.svelte'

let audio: AudioContext | undefined

/** Two soft notes, like the bell at a shop counter. */
export function chime() {
  audio ??= new AudioContext()
  void audio.resume()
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

export function say(text: string) {
  if (!('speechSynthesis' in window)) return
  const line = new SpeechSynthesisUtterance(text)
  line.lang = lang.code === 'ko' ? 'ko-KR' : 'en-US'
  speechSynthesis.speak(line)
}
