<script lang="ts">
  // The number of a seat, as it stands on its screen. It is lit while the PC is on.
  let { number, lit = true, size = 32 }: { number: number; lit?: boolean; size?: number } = $props()
</script>

<span class={['sign', { lit }]} style:--size="{size}px">{number}</span>

<style>
  span {
    display: inline-grid;
    flex: none;
    place-items: center;
    min-width: var(--size);
    height: var(--size);
    padding: 0 calc(var(--size) / 6);
    border-radius: 4px;
    background: var(--raised-2);
    color: var(--ink-2);
    font-size: calc(var(--size) * 0.64);
  }
  .lit {
    background: var(--signal);
    color: var(--signal-ink);
  }
</style>
