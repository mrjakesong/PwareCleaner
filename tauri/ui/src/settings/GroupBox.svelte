<!-- CleanerGroupBox of Style/CleanerGroupBox.swift: a header, then the content in a rounded
     box of the secondary background. -->
<script lang="ts">
  import type { Snippet } from "svelte";

  let { title = "", header = undefined, children }: { title?: string; header?: Snippet | undefined; children: Snippet } = $props();
</script>

<section class="group">
  {#if header}
    <div class="header">{@render header()}</div>
  {:else if title}
    <h2>{title}</h2>
  {/if}
  <div class="box">{@render children()}</div>
</section>

<style>
  .group {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  h2,
  .header {
    margin: 0;
    font-size: var(--font-title2);
    font-weight: 400;
  }
  .header {
    display: flex;
    align-items: center;
  }
  .box {
    padding: 10px;
    border-radius: 7px;
    background: var(--secondary-bg);
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--primary-text) 12%, transparent);
  }
</style>
