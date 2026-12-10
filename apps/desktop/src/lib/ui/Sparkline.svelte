<script lang="ts">
  let {
    values,
    label,
    width = 72,
    height = 18,
  }: {
    values: number[];
    label: string;
    width?: number;
    height?: number;
  } = $props();

  const points = $derived.by(() => {
    if (values.length === 0) {
      return "";
    }
    const max = Math.max(...values, 1);
    const step = values.length > 1 ? width / (values.length - 1) : width;
    return values
      .map((value, index) => {
        const x = index * step;
        const y = height - (value / max) * (height - 2) - 1;
        return `${x.toFixed(1)},${y.toFixed(1)}`;
      })
      .join(" ");
  });
</script>

<svg
  class="sparkline"
  viewBox={`0 0 ${width} ${height}`}
  {width}
  {height}
  role="img"
  aria-label={label}
  preserveAspectRatio="none"
>
  {#if points}
    <polyline
      {points}
      fill="none"
      stroke="var(--accent)"
      stroke-width="1.5"
      stroke-linejoin="round"
      stroke-linecap="round"
    />
  {/if}
</svg>

<style>
  .sparkline {
    display: block;
    overflow: visible;
  }
</style>
