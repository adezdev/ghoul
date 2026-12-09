<script lang="ts">
  import Home from "./lib/Home.svelte";
  import Splash from "./lib/Splash.svelte";

  const view = new URLSearchParams(window.location.search).get("view");
</script>

{#if view === "splash"}
  <Splash />
{:else}
  <Home />
{/if}
