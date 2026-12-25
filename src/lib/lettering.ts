// Measurements of the sign lettering, for the places where it has to fit exactly.
const pen = document.createElement('canvas').getContext('2d')!

/** Resolves once both the Latin and the Korean half of Do Hyeon can be measured. */
export const lettering = document.fonts.load('16px "Do Hyeon"', '1가')

function measure(text: string) {
  pen.font = '100px "Do Hyeon"'
  return pen.measureText(text)
}

/** Advance width per em. */
export const width = (text: string) => measure(text).width / 100

/** The painted area at 100px, as an SVG view box around text drawn at the origin. */
export function ink(text: string) {
  const m = measure(text)
  return { x: -m.actualBoundingBoxLeft, y: -m.actualBoundingBoxAscent, w: m.actualBoundingBoxLeft + m.actualBoundingBoxRight, h: m.actualBoundingBoxAscent + m.actualBoundingBoxDescent }
}
