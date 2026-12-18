<!-- One line of a settings group: its symbol (15 points), its title with an optional "i", then
     what is on the right (a switch, a menu…). -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import Symbol from "../lib/Symbol.svelte";
  import InfoButton from "../files/InfoButton.svelte";

  let {
    icon,
    title,
    info = "",
    below = undefined,
    children,
  }: { icon: string; title: string; info?: string; below?: Snippet | undefined; children?: Snippet } = $props();
</script>

<div class="row">
  <span class="icon">{#if icon}<Symbol name={icon} size={15} />{/if}</span>
  <div class="text">
    <div class="title">
      <span>{title}</span>
      {#if info}<InfoButton text={info} />{/if}
    </div>
    {#if below}{@render below()}{/if}
  </div>
  <span class="spacer"></span>
  {#if children}{@render children()}{/if}
</div>

<style>
  .row {
    display: flex;
    align-items: center;
    padding: 5px;
  }
  .icon {
    display: flex;
    flex: none;
    width: 15px;
    margin-right: 16px;
  }
  .text {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .title {
    display: flex;
    align-items: center;
    font-size: var(--font-callout);
  }
  .spacer {
    flex: 1;
  }
</style>
