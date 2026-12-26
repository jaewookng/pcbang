<script lang="ts">
  import { Eye } from '@lucide/svelte'
  import { duration, money, timeOfDay } from '../lib/format'
  import { pick, t } from '../lib/i18n.svelte'
  import { clock } from '../lib/line.svelte'
  import LanguageSwitch from '../lib/LanguageSwitch.svelte'
  import { ink, lettering } from '../lib/lettering'
  import { gameName } from '../lib/names'
  import type { Gate, Program } from '../lib/shell'
  import type { SeatView, Venue } from '../lib/types'
  import Desk from './Desk.svelte'

  type Props = {
    venue: Venue
    view: SeatView
    /** Where the counter opens, one address a line, and what it asks for there, if this PC runs the server
        itself. The PIN is only here for as long as no counter is open. */
    address: string | undefined
    pin: string | undefined
    programs: Program[] | undefined
    stopped: Gate | undefined
    act: (path: string, body?: unknown) => Promise<boolean>
    launch: (program: string) => void
    /** Shows what the counter sees of this PC. */
    about: (() => void) | undefined
  }
  let { venue, view, address, pin, programs, stopped, act, launch, about }: Props = $props()

  const free = $derived(programs?.filter((p) => !p.game) ?? [])
  const said = $derived(view.session ? undefined : view.messages.findLast((m) => m.sender === 'counter'))

  let ready = $state(false)
  void lettering.then(() => (ready = true))

  // Drawn from its painted bounds, so the number lines up with everything else to the pixel.
  const plate = $derived(ready ? ink(String(view.seat)) : undefined)
  const zone = $derived(venue.zones.find((z) => z.seats.includes(view.seat)))
</script>

<main class={{ taken: view.session }}>
  <header>
    <p class="sign venue">{pick(venue.name)}</p>
    <div class="tools">
      {#if about}<button class="corner" onclick={about}>{t('this_pc')}</button>{/if}
      <LanguageSwitch />
      <time class="sign">{timeOfDay(clock.now)}</time>
    </div>
  </header>

  <section class="plate" aria-label={t('seat_n', { seat: view.seat })}>
    {#if plate}
      <svg viewBox="{plate.x} {plate.y} {plate.w} {plate.h}" preserveAspectRatio="xMinYMid meet" style:--ratio={plate.w / plate.h} aria-hidden="true"><text>{view.seat}</text></svg>
    {/if}
    {#if said}<p class="zone said">{said.body} <time class="muted">{timeOfDay(said.at)}</time></p>
    {:else if zone}<p class="zone">{pick(zone.name)}</p>{/if}
    {#if free.length}
      <div class="free">
        <span class="muted">{t('free_to_use')}</span>
        {#each free as program (program.id)}<button class="button" onclick={() => launch(program.id)}>{gameName(program, venue)}</button>{/each}
      </div>
    {/if}
  </section>

  <section class="desk"><Desk {venue} {view} wanted={stopped && gameName(stopped, venue)} {act} /></section>

  <footer>
    <div class="left">
      <div class="small">
        <ul class="notices" aria-label={t('notices')}>
          {#each venue.notices as notice (notice)}<li>{pick(notice)}</li>{/each}
        </ul>
        {#if about}<button class="sees" onclick={about}><Eye size={16} />{t('counter_sees')}</button>{/if}
      </div>
      {#if pin}
        <dl class="counter" aria-label={t('counter')}>
          {#if address}
            <div>
              <dt>{t('counter')}</dt>
              {#each address.split('\n') as one (one)}<dd class="address">{one}</dd>{/each}
            </div>
          {/if}
          <div><dt>{t('pin')}</dt><dd class="sign">{pin}</dd></div>
        </dl>
      {/if}
    </div>
    <dl aria-label={t('prices')}>
      {#each venue.packages as p (p.minutes)}
        <div><dt>{duration(p.minutes)}</dt><dd class="sign">{money(p.price)}</dd></div>
      {/each}
    </dl>
  </footer>
</main>

<style>
  main {
    display: grid;
    grid-template: auto minmax(0, 1fr) auto / minmax(0, 1fr) minmax(400px, 28%);
    column-gap: 64px;
    height: 100%;
    padding: 40px 64px 32px;
  }
  header {
    grid-column: 1 / -1;
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .venue {
    font-size: 28px;
  }
  .tools {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .tools time {
    margin-left: 16px;
    font-size: 24px;
  }

  /* The number has to be found from the aisle: a free seat is lit, a taken one is not. It takes the space that
     everything else leaves. */
  .plate {
    display: flex;
    flex-direction: column;
    justify-content: center;
    min-width: 0;
    min-height: 0;
    padding: 24px 0;
  }
  svg {
    flex: 0 1 min(56vh, 50vw / var(--ratio));
    min-height: 0;
    width: 100%;
    fill: var(--signal);
  }
  .taken svg {
    fill: var(--raised-2);
  }
  text {
    font: 100px 'Do Hyeon';
  }
  .zone {
    margin-top: 40px;
    color: var(--ink-2);
    font-size: 20px;
  }
  .said {
    color: var(--ink);
    font-size: 28px;
    font-weight: 500;
  }
  .said time {
    font-size: 15px;
    font-weight: 400;
  }
  .free {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    margin-top: 24px;
  }
  .free .muted {
    margin-right: 8px;
  }
  .desk {
    align-self: center;
  }

  footer {
    grid-column: 1 / -1;
    display: grid;
    grid-template-columns: subgrid;
    align-items: end;
    padding-top: 24px;
    border-top: 1px solid var(--line);
    font-size: 14px;
  }
  .left {
    display: flex;
    flex-wrap: wrap;
    align-items: end;
    justify-content: space-between;
    gap: 16px 32px;
  }
  .small {
    flex: 1 1 280px;
    max-width: 480px;
  }
  .notices,
  dt {
    color: var(--ink-2);
  }
  .sees {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 4px;
    color: var(--ink-2);
    text-align: left;
  }
  .sees:hover {
    color: var(--ink);
  }
  dl {
    display: flex;
    flex-wrap: wrap;
    gap: 16px 32px;
  }
  dd {
    margin-top: 4px;
    font-size: 22px;
    line-height: 28px;
  }
  .address {
    font-size: 18px;
    font-weight: 500;
  }
  .address + .address {
    margin-top: 0;
  }

  /* As a window on a small laptop. The counter's address and PIN always stay in sight. */
  @media (max-height: 760px) {
    main {
      padding-block: 24px 20px;
    }
    .plate {
      padding: 20px 0 16px;
    }
    .zone {
      margin-top: 16px;
      font-size: 17px;
    }
    .free {
      margin-top: 12px;
    }
    footer {
      padding-top: 16px;
    }
    .notices {
      display: none;
    }
  }
  @media (max-width: 1200px) {
    main {
      grid-template-columns: 1fr 360px;
      column-gap: 32px;
      padding-inline: 32px;
    }
    dl {
      column-gap: 20px;
    }
    dd {
      font-size: 18px;
      line-height: 24px;
    }
    .address {
      font-size: 16px;
    }
  }
  @media (max-width: 1000px) {
    .notices {
      display: none;
    }
  }
</style>
