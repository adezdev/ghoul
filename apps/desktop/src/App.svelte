<script lang="ts">
  import Settings from "./lib/Settings.svelte";
  import Splash from "./lib/Splash.svelte";

  const view = new URLSearchParams(window.location.search).get("view");
</script>

{#if view === "splash"}
  <Splash />
{:else}
  <Settings />
{/if}
