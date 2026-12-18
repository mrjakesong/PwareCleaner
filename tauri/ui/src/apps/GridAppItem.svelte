<!-- One app of the grid (port of Views/AppsView/GridAppItem.swift). -->
<script lang="ts">
  import Symbol from "../lib/Symbol.svelte";
  import CircleCheckbox from "../lib/CircleCheckbox.svelte";
  import { iconURL, type AppRow } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import { getPref } from "../lib/prefs.svelte";
  import { appState } from "../state.svelte";
  import { toggleApp, toggleTicked } from "./selection";

  let { app }: { app: AppRow } = $props();
  const selected = $derived(appState.appInfo?.path === app.path);
  const multiSelect = $derived(getPref("settings.interface.multiSelect"));
  const glass = $derived(getPref("settings.general.glass"));
</script>

<div class="cell" class:selected class:filled={selected && !glass}>
  {#if multiSelect}
    <div class="tick">
      <CircleCheckbox checked={appState.externalPaths.includes(app.path)} label={app.name} ontoggle={() => toggleTicked(app)} />
    </div>
  {/if}
  <button class="app" onclick={() => toggleApp(app)}>
    <img class="icon" src={iconURL(app.path, 48)} alt="" loading="lazy" draggable="false" />
    <span class="name-line">
      {#if app.protection !== "none"}
        <span class="lock"><Symbol name="lock.fill" size={8} label={t("Protected app")} /></span>
      {/if}
      <span class="name">{app.name}</span>
    </span>
    <span class="size">{app.size === 0 ? "..." : app.sizeText}</span>
  </button>
  <span class="overlay" aria-hidden="true">
    <span class="close"><Symbol name="xmark" size={14} weight="medium" /></span>
  </span>
</div>

<style>
  .cell {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 8px;
    border-radius: 12px;
  }
  .cell.filled {
    background: var(--secondary-bg);
  }
  .cell:hover {
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--primary-text) 30%, transparent);
  }
  .cell.selected {
    box-shadow: inset 0 0 0 2px var(--accent);
  }
  .app {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    width: 100%;
  }
  .icon {
    width: 48px;
    height: 48px;
    border-radius: 12px;
    object-fit: contain;
  }
  .name-line {
    display: flex;
    align-items: baseline;
    gap: 3px;
    color: var(--primary-text);
  }
  .lock {
    opacity: 0.5;
  }
  .name {
    font-size: 12px;
    text-align: center;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .selected .name {
    font-weight: 500;
  }
  .size {
    min-width: 50px;
    text-align: center;
    font-size: 9px;
    white-space: nowrap;
    color: color-mix(in srgb, var(--primary-text) 60%, transparent);
  }
  /* Selected and hovered: dimmed, with a cross to close. */
  .overlay {
    position: absolute;
    inset: 0;
    display: none;
    align-items: center;
    justify-content: center;
    border-radius: 12px;
    background: color-mix(in srgb, var(--primary-bg) 80%, transparent);
    pointer-events: none;
  }
  .selected:hover .overlay {
    display: flex;
  }
  .close {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    border-radius: 50%;
    background: color-mix(in srgb, var(--secondary-bg) 90%, transparent);
    color: var(--primary-text);
  }
</style>
