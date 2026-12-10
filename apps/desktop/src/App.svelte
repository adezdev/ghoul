<script lang="ts">
  import Shell from "./lib/Shell.svelte";
  import Splash from "./lib/Splash.svelte";

  const view = new URLSearchParams(window.location.search).get("view");
</script>

{#if view === "splash"}
  <Splash />
{:else}
  <Shell />
{/if}
