<script lang="ts">
  // The room as it is, seen from the counter. Seats in use are the screens that are on.
  import { Cigarette, CookingPot, DoorOpen, Store, Toilet } from '@lucide/svelte'
  import { t, type Key } from '../lib/i18n.svelte'
  import type { FloorSeat, Venue } from '../lib/types'
  import { desk } from './desk.svelte'
  import Tile from './Tile.svelte'

  let { venue, seats }: { venue: Venue; seats: FloorSeat[] } = $props()

  const icons = { counter: Store, kitchen: CookingPot, door: DoorOpen, wc: Toilet, smoking: Cigarette }
  const byId = $derived(new Map(seats.map((s) => [s.id, s])))

  // Aisles are thinner than rows of desks, so the desks get the space.
  const track = (count: number, seated: (i: number) => boolean, used: (i: number) => boolean, seat: string) =>
    Array.from({ length: count }, (_, i) => (seated(i) ? seat : used(i) ? '44px' : 'minmax(12px, 28px)')).join(' ')
  const rows = $derived(track(venue.rows, (y) => venue.plan.some((c) => c.y === y && c.seat), (y) => venue.plan.some((c) => c.y === y), 'minmax(64px, 124px)'))
  const columns = $derived(track(venue.columns, (x) => venue.plan.some((c) => c.x === x && c.seat), () => false, 'minmax(0, 128px)'))
</script>

<div class="room">
  {#if desk.moving !== undefined}
    <p class="moving">
      {t('move_where', { seat: desk.moving })}
      <button class="button" onclick={() => (desk.moving = undefined)}>{t('cancel')}</button>
    </p>
  {/if}
  <div class="plan" style:grid-template-rows={rows} style:grid-template-columns={columns}>
    {#each venue.plan as cell (`${cell.x},${cell.y}`)}
      {const seat = $derived(cell.seat !== undefined ? byId.get(cell.seat) : undefined)}
      <div class="cell" style:grid-row={cell.y + 1} style:grid-column="{cell.x + 1} / span {cell.w}">
        {#if seat}
          <Tile {seat} />
        {:else if cell.fixture}
          {const Icon = $derived(icons[cell.fixture])}
          <p class="fixture"><Icon size={16} />{t(`fixture_${cell.fixture}` as Key)}</p>
        {/if}
      </div>
    {/each}
  </div>
</div>

<style>
  .room {
    position: relative;
    height: 100%;
  }
  .plan {
    display: grid;
    gap: 6px;
    place-content: safe center;
    max-width: 1608px;
    height: 100%;
    margin: 0 auto;
    padding: 24px;
    overflow: auto; /* a big room on a small screen */
  }
  .cell {
    min-width: 0;
    min-height: 0;
  }
  .fixture {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    height: 100%;
    border-top: 1px solid var(--line-2);
    color: var(--ink-3);
    font-size: 13px;
    white-space: nowrap;
    overflow: hidden;
  }
  .moving {
    position: absolute;
    z-index: 1;
    bottom: 16px;
    left: 50%;
    transform: translateX(-50%);
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 8px 8px 8px 20px;
    border-radius: 12px;
    background: var(--signal);
    color: var(--signal-ink);
    font-weight: 500;
    white-space: nowrap;
  }
  .moving .button {
    background: var(--signal-ink);
    color: var(--signal);
  }

  @media (max-width: 1339px) {
    .plan {
      gap: 4px;
      padding: 16px;
    }
  }
</style>
