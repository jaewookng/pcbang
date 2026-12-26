import { pick } from './i18n.svelte'
import type { GameName, Venue } from './types'

/** Games in venue.toml have a name in each language, others only the one that they have on their PC. */
export function gameName(game: GameName, venue: Venue | undefined): string {
  const listed = venue?.games.find((g) => g.id === game.id)
  return listed ? pick(listed.name) : game.name || game.id
}
