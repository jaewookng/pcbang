// How the sign of a game is painted, as they hang on a building with a PC bang in it, and what the game is called in
// Korea. All others get a plain sign, the same one every time.
import { lang } from './i18n.svelte'
import type { Named } from './types'

export type Shape = 'plain' | 'wide' | 'tall'
type Sign = { ko?: string; paint: [string, string]; shape?: Shape }

const signs: Record<string, Sign> = {
  lol: { ko: '리그 오브 레전드', paint: ['#1D4E9E', '#FFFFFF'], shape: 'wide' },
  valorant: { ko: '발로란트', paint: ['#D8402F', '#FFFFFF'] },
  overwatch: { ko: '오버워치', paint: ['#F2EDDF', '#C9511F'] },
  fconline: { paint: ['#F2EDDF', '#17633F'] },
  pubg: { ko: '배틀그라운드', paint: ['#F0B92B', '#1B1A17'], shape: 'wide' },
  suddenattack: { ko: '서든어택', paint: ['#2B2C2F', '#F0B92B'], shape: 'tall' },
  maplestory: { ko: '메이플스토리', paint: ['#C9511F', '#FFFFFF'], shape: 'tall' },
  lostark: { ko: '로스트아크', paint: ['#17633F', '#F2EDDF'] },
  dnf: { ko: '던전앤파이터', paint: ['#F2EDDF', '#1D4E9E'] },
  starcraft: { ko: '스타크래프트', paint: ['#1D4E9E', '#F0B92B'] },
  starcraft2: { ko: '스타크래프트 II', paint: ['#1D4E9E', '#F2EDDF'] },
  cs2: { ko: '카운터 스트라이크 2', paint: ['#F0B92B', '#1B1A17'] },
  minecraft: { ko: '마인크래프트', paint: ['#17633F', '#FFFFFF'] },
  bedrock: { ko: '마인크래프트', paint: ['#17633F', '#FFFFFF'] },
  roblox: { ko: '로블록스', paint: ['#F2EDDF', '#1B1A17'] },
  diablo4: { ko: '디아블로 IV', paint: ['#2B2C2F', '#E8503A'] },
  wow: { ko: '월드 오브 워크래프트', paint: ['#1D4E9E', '#F0B92B'], shape: 'wide' },
  hearthstone: { ko: '하스스톤', paint: ['#C9511F', '#F2EDDF'] },
  kartrider: { ko: '카트라이더', paint: ['#D8402F', '#F2EDDF'] },
  blackdesert: { ko: '검은사막', paint: ['#2B2C2F', '#F2EDDF'] },
  genshin: { ko: '원신', paint: ['#F2EDDF', '#1D4E9E'] },
  apex: { ko: '에이펙스 레전드', paint: ['#D8402F', '#FFFFFF'] },
  steam: { ko: '스팀', paint: ['#2B2C2F', '#F2EDDF'] },
  discord: { ko: '디스코드', paint: ['#2B2C2F', '#F2EDDF'] },
  browser: { ko: '인터넷', paint: ['#2B2C2F', '#F2EDDF'] },
}
const paints: Sign['paint'][] = [
  ['#17633F', '#F2EDDF'],
  ['#F2EDDF', '#1D4E9E'],
  ['#C9511F', '#FFFFFF'],
  ['#2B2C2F', '#F0B92B'],
  ['#F2EDDF', '#17633F'],
  ['#1D4E9E', '#FFFFFF'],
  ['#F0B92B', '#1B1A17'],
  ['#F2EDDF', '#C9511F'],
]

export const gameName = (game: Named): string => (lang.code === 'ko' && signs[game.id]?.ko) || game.name || game.id

/** For searching: somebody may type either name. */
export const bothNames = (game: Named): string => `${game.name} ${signs[game.id]?.ko ?? ''}`

export function signOf(game: Named): { paint: Sign['paint']; shape: Shape } {
  const known = signs[game.id]
  if (known) return { paint: known.paint, shape: known.shape ?? 'plain' }
  const sum = [...game.id].reduce((n, letter) => (n * 31 + letter.charCodeAt(0)) % 9973, 7)
  return { paint: paints[sum % paints.length]!, shape: game.name.length > 16 ? 'wide' : 'plain' }
}
