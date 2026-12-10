<script lang="ts">
  let {
    value = 0,
    indeterminate = false,
    label,
  }: {
    value?: number;
    indeterminate?: boolean;
    label: string;
  } = $props();

  const percent = $derived(Math.min(100, Math.max(0, value)));
</script>

<div
  class="track"
  role="progressbar"
  aria-label={label}
  aria-valuemin={0}
  aria-valuemax={100}
  aria-valuenow={indeterminate ? undefined : Math.round(percent)}
>
  {#if indeterminate}
    <div class="bar indeterminate"></div>
  {:else}
    <div class="bar" style:width={`${percent}%`}></div>
  {/if}
</div>

<style>
  .track {
    position: relative;
    width: 100%;
    height: 3px;
    overflow: hidden;
    border-radius: var(--radius-control);
    background: var(--stroke-control);
  }

  .bar {
    height: 100%;
    border-radius: var(--radius-control);
    background: var(--accent);
    transition: width var(--motion-control) var(--ease-standard);
  }

  .indeterminate {
    width: 30%;
    animation: indeterminate 1.4s var(--ease-standard) infinite;
  }

  @media (prefers-reduced-motion: reduce) {
    .indeterminate {
      width: 100%;
      animation: none;
      opacity: 0.5;
    }
  }

  @media (forced-colors: active) {
    .bar {
      background: Highlight;
    }
  }
</style>
