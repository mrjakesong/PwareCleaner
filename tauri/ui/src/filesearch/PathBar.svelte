<!-- PathStatusBar of Views/FileSearchView.swift: the path of the item selected, each part opening
     a Finder window there. -->
<script lang="ts">
  import Symbol from "../lib/Symbol.svelte";
  import { api } from "../lib/api";
  import { pathParts } from "./searchList";

  let { path }: { path: string } = $props();
  const parts = $derived(pathParts(path));
</script>

<div class="bar">
  {#each parts as part, index (part.path)}
    <button title={part.path} onclick={() => void api.openFinderAt(part.path)}>{part.name}</button>
    {#if index < parts.length - 1}
      <span class="chevron"><Symbol name="chevron.right" size={8} /></span>
    {/if}
  {/each}
</div>

<style>
  .bar {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 4px;
    overflow-x: auto;
    scrollbar-width: none;
    font-size: var(--font-caption);
  }
  .bar::-webkit-scrollbar {
    display: none;
  }
  button {
    flex: none;
    color: var(--primary-text);
    white-space: nowrap;
  }
  .chevron {
    flex: none;
    display: flex;
    color: var(--secondary-text);
  }
</style>
