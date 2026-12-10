<script lang="ts">
  import type { Snippet } from "svelte";

  let {
    tone = "error",
    role = "alert",
    children,
  }: {
    tone?: "error" | "success" | "info";
    role?: "alert" | "status";
    children: Snippet;
  } = $props();
</script>

<p class="note" data-tone={tone} {role}>
  {@render children()}
</p>

<style>
  .note {
    margin: var(--space-2) 0 0;
    color: var(--status-critical);
    font-size: var(--text-caption-size);
    line-height: var(--text-caption-line);
  }

  .note[data-tone="success"] {
    color: var(--status-success);
  }

  .note[data-tone="info"] {
    color: var(--text-secondary);
  }

  @media (forced-colors: active) {
    .note {
      color: CanvasText;
    }
  }
</style>
