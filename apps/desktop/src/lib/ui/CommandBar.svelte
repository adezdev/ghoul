<script lang="ts">
  import type { Action } from "../actions";
  import Button from "./Button.svelte";
  import Tooltip from "./Tooltip.svelte";

  let { actions }: { actions: Action[] } = $props();
</script>

<div class="bar" role="toolbar" aria-label="Page actions">
  {#each actions as action (action.id)}
    <Tooltip text={action.title} shortcut={action.shortcut}>
      <Button
        variant="subtle"
        size="small"
        icon={action.icon}
        disabled={!action.enabled()}
        ariaLabel={action.title}
        onclick={() => action.run()}
      >
        {action.title}
      </Button>
    </Tooltip>
  {/each}
</div>

<style>
  .bar {
    display: flex;
    align-items: center;
    gap: var(--space-1);
  }

  .bar :global(.button) {
    gap: var(--space-1);
  }
</style>
