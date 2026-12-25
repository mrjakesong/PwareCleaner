<!-- A row of the Updates page's list (Views/AppsUpdaterView/UpdateRowViewSidebar.swift): icon,
     name, installed → available version; selected, a cross on its right closes it. -->
<script lang="ts">
  import Symbol from "../lib/Symbol.svelte";
  import { api, iconURL, type UpdateRow } from "../lib/api";
  import { getPref } from "../lib/prefs.svelte";
  import { rowVersion } from "./versions";

  let { row, selected, onselect }: { row: UpdateRow; selected: boolean; onselect: () => void } = $props();

  let hovered = $state(false);
  const glass = $derived(getPref("settings.general.glass"));
  const pieces = $derived(rowVersion(row));

  // The notes of `releaseNotesLink`, read once the row is shown (`.task(id:)`).
  $effect(() => {
    if (row.releaseNotesLink && row.fetchedNotes === null) void api.updaterFetchNotes(row.id).catch(() => {});
  });
</script>

<button
  class={["row", { filled: selected && !glass }]}
  onclick={onselect}
  onmouseenter={() => (hovered = true)}
  onmouseleave={() => (hovered = false)}
>
  <img src={iconURL(row.app.path, 30)} alt="" width="30" height="30" />
  <span class="texts">
    <span class={["name", { big: selected }]}>{row.app.appName}</span>
    <span class="version">
      {#each pieces as piece, index (index)}<span class={piece.tone}>{piece.text}</span>{/each}
    </span>
  </span>
  {#if hovered || selected}
    <span class={["marker", { on: selected }]}>
      {#if selected}<Symbol name="xmark" size={10} weight="medium" />{/if}
    </span>
  {/if}
</button>

<style>
  .row {
    position: relative;
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    height: 45px;
    padding: 5px 34px 5px 10px;
    border-radius: 8px;
    text-align: left;
    color: var(--primary-text);
  }
  .row.filled {
    background: var(--secondary-bg);
  }
  img {
    flex: none;
    border-radius: 8px;
  }
  .texts {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .name,
  .version {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .name {
    font-size: 12px;
  }
  .name.big {
    font-size: 14px;
  }
  .version {
    font-size: var(--font-footnote);
  }
  .old {
    color: var(--orange);
  }
  .new {
    color: var(--green);
  }
  .secondary {
    color: var(--secondary-text);
  }
  .marker {
    position: absolute;
    right: 7px;
    top: 50%;
    width: 2px;
    height: 25px;
    margin-top: -12.5px;
    border-radius: 50px;
    background: color-mix(in srgb, var(--primary-text) 50%, transparent);
    display: flex;
    align-items: center;
    justify-content: center;
    color: white;
    transition:
      width 0.2s var(--ease),
      height 0.2s var(--ease),
      border-radius 0.2s var(--ease);
  }
  .marker.on {
    width: 20px;
    height: 20px;
    margin-top: -10px;
    border-radius: 6px;
    background: var(--accent);
  }
</style>
