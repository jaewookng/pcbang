<script lang="ts">
  import { duration } from '../lib/format'
  import { t } from '../lib/i18n.svelte'
  import Switch from '../lib/Switch.svelte'
  import type { Rules } from '../lib/types'
  import { desk } from './desk.svelte'

  let { rules }: { rules: Rules } = $props()

  const reminders = [
    ['away', 'ring_away', [5, 10, 15, 30, 60]],
    ['long', 'ring_long', [60, 90, 120, 180, 240]],
    ['food', 'ring_food', [60, 120, 180, 240, 300]],
  ] as const
  /** Somebody may have chosen another number without this page. */
  const choices = (all: readonly number[], chosen: number) => (chosen && !all.includes(chosen) ? [...all, chosen].sort((a, b) => a - b) : all)
</script>

<section>
  <h2 class="sign">{t('settings')}</h2>
  <Switch on={rules.games} label={t('rule_games')} hint={t('rule_games_hint')} change={(games) => desk.act('rules', { games })} />
  <h3>{t('rings')}</h3>
  {#each reminders as [kind, label, minutes] (kind)}
    <label>
      <span>{t(label)}</span>
      <select class="field" value={rules[kind]} onchange={(e) => desk.act('rules', { [kind]: Number(e.currentTarget.value) })}>
        <option value={0}>{t('never')}</option>
        {#each choices(minutes, rules[kind]) as n (n)}<option value={n}>{duration(n)}</option>{/each}
      </select>
    </label>
  {/each}
  <p class="muted ipad">{t('screen_hint')}</p>
</section>

<style>
  section {
    display: grid;
    gap: 12px;
  }
  h2 {
    font-size: 24px;
  }
  h3 {
    margin-top: 8px;
    font-weight: 500;
  }
  label {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    color: var(--ink-2);
    font-size: 14px;
    line-height: 1.35;
  }
  .field {
    flex: none;
    width: 112px;
    height: max(40px, var(--tap));
    padding: 0 8px;
    color: var(--ink);
  }
  .ipad {
    display: none;
    margin-top: 8px;
    font-size: 13px;
  }
  @media (pointer: coarse) {
    .ipad {
      display: block;
    }
  }
</style>
