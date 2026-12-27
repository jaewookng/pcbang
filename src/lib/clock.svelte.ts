/** The counter's clock, one step per second. Between its messages this runs on a stopwatch and not on the clock of this
 *  device, which may be wrong, and which may be corrected at any moment. */
export const clock = $state({ now: Math.floor(Date.now() / 1000) })

const stopwatch = () => performance.now() / 1000
let offset = Date.now() / 1000 - stopwatch()
setInterval(() => (clock.now = Math.floor(stopwatch() + offset)), 200)

export function setClock(now: number) {
  offset = now - stopwatch()
  clock.now = Math.floor(now)
}
