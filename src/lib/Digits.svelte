<script lang="ts">
  // Do Hyeon has no tabular figures, so each digit gets a box of its own. Without it a clock wobbles.
  let { value }: { value: string } = $props()
</script>

<span class="digits" aria-label={value}>
  {#each value as c, i (i)}<span aria-hidden="true" class={{ thin: c === ':' }}>{c}</span>{/each}
</span>

<style>
  .digits {
    display: inline-flex;
    white-space: nowrap;
  }
  .digits > span {
    display: inline-block;
    width: 0.56em;
    text-align: center;
  }
  .digits > .thin {
    width: 0.3em;
  }
</style>
