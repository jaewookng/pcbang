<script lang="ts">
  type Props = { on: boolean; label: string; hint?: string; change: (on: boolean) => unknown }
  let { on, label, hint, change }: Props = $props()
</script>

<button type="button" role="switch" aria-checked={on} onclick={() => change(!on)}>
  <span>{label}{#if hint}<small>{hint}</small>{/if}</span>
  <i></i>
</button>

<style>
  button {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    width: 100%;
    min-height: max(40px, var(--tap));
    text-align: left;
    font-weight: 500;
  }
  small {
    display: block;
    color: var(--ink-2);
    font-size: 13px;
    font-weight: 400;
    line-height: 1.4;
  }
  i {
    flex: none;
    width: 44px;
    height: 24px;
    padding: 2px;
    border-radius: 12px;
    background: var(--raised-2);
    transition: background-color 140ms var(--ease);
  }
  i::after {
    content: '';
    display: block;
    width: 20px;
    height: 20px;
    border-radius: 10px;
    background: var(--ink-2);
    transition: transform 140ms var(--ease), background-color 140ms var(--ease);
  }
  [aria-checked='true'] i {
    background: var(--signal);
  }
  [aria-checked='true'] i::after {
    transform: translateX(20px);
    background: var(--signal-ink);
  }
</style>
