<script lang="ts">
  /** How much of the time in this session is left, 0 to 1. */
  let { share, tone = 'plain' }: { share: number; tone?: 'plain' | 'low' | 'over' } = $props()
</script>

<div class="bar {tone}"><i style:transform="scaleX({Math.min(1, Math.max(0, share))})"></i></div>

<style>
  .bar {
    height: 4px;
    background: var(--line);
    overflow: hidden;
  }
  i {
    display: block;
    height: 100%;
    background: var(--ink-2);
    transform-origin: left;
    transition: transform 300ms linear;
  }
  .low i {
    background: var(--signal);
  }
  .over {
    background: var(--stop);
  }
</style>
