<!-- One app of the list (port of Views/AppsView/AppListItems.swift). -->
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
  const minimal = $derived(getPref("settings.interface.minimalist"));
  const multiSelect = $derived(getPref("settings.interface.multiSelect"));
  const glass = $derived(getPref("settings.general.glass"));
</script>

<div class={["item", { selected, filled: selected && !glass }]}>
  {#if multiSelect}
    <span class="tick">
      <CircleCheckbox checked={appState.externalPaths.includes(app.path)} label={app.name} ontoggle={() => toggleTicked(app)} />
    </span>
  {/if}
  <button class={["row", { "with-tick": multiSelect }]} onclick={() => toggleApp(app)}>
    <img class="icon" src={iconURL(app.path, 30)} alt="" loading="lazy" draggable="false" />
    {#if minimal}
      <span class="name-line">
        <span class={["name", { big: selected }]}>{app.name}</span>
        {#if app.protection !== "none"}
          <span
            class="lock"
            title={app.protection === "macOS" ? t("This app is protected by macOS and cannot be removed.") : t("Protected app")}
          >
            <Symbol name="lock.fill" size={9} label={app.protection === "macOS" ? undefined : t("Protected app")} />
          </span>
        {/if}
      </span>
      <span class="spacer"></span>
      {#if !selected}
        <span class="size">{app.size === 0 ? "" : app.sizeText}</span>
      {/if}
    {:else}
      <span class="details">
        <span class="name-line">
          <span class={["name", { big: selected }]}>{app.name}</span>
          {#if app.protection !== "none"}
            <span class="lock"><Symbol name="lock.fill" size={9} /></span>
          {/if}
        </span>
        <span class="info">
          <span>v{app.version}</span>
          <span>•</span>
          <span class="info-size">{app.sizeText}</span>
        </span>
      </span>
    {/if}
  </button>
  <!-- On hover a thin bar, when shown a square with a cross (the morphing shape). -->
  <span class="marker" aria-hidden="true">
    <span class="shape"></span>
    {#if selected}
      <span class="cross"><Symbol name="xmark" size={10} weight="medium" /></span>
    {/if}
  </span>
</div>

<style>
  .item {
    position: relative;
    display: flex;
    align-items: center;
    border-radius: 8px;
  }
  .item.filled {
    background: var(--secondary-bg);
  }
  .tick {
    padding-left: 16px;
    margin-right: 8px;
  }
  .row {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 8px;
    height: 45px;
    padding: 5px 16px 5px 10px;
    color: var(--primary-text);
    text-align: left;
  }
  .row.with-tick {
    padding-left: 0;
  }
  .icon {
    width: 30px;
    height: 30px;
    flex: none;
    border-radius: 8px;
    object-fit: contain;
  }
  .name-line {
    display: flex;
    align-items: center;
    gap: 4px;
    min-width: 0;
  }
  .name {
    font-size: 12px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .name.big {
    font-size: 14px;
  }
  .lock {
    display: flex;
    opacity: 0.5;
  }
  .spacer {
    flex: 1;
  }
  .size {
    min-width: 60px;
    text-align: right;
    font-size: 10px;
    color: color-mix(in srgb, var(--primary-text) 50%, transparent);
    white-space: nowrap;
  }
  .details {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .info {
    display: flex;
    gap: 5px;
    font-size: var(--font-footnote);
    opacity: 0.5;
    white-space: nowrap;
  }
  .info-size {
    min-width: 60px;
  }
  .marker {
    position: absolute;
    right: 7px;
    top: 50%;
    width: 20px;
    height: 25px;
    transform: translateY(-50%);
    display: none;
    align-items: center;
    justify-content: center;
    pointer-events: none;
  }
  .item:hover .marker,
  .item.selected .marker {
    display: flex;
  }
  .shape {
    position: absolute;
    width: 2px;
    height: 25px;
    border-radius: 50px;
    background: color-mix(in srgb, var(--primary-text) 50%, transparent);
    transition:
      width 0.2s var(--ease),
      height 0.2s var(--ease),
      border-radius 0.2s var(--ease),
      background-color 0.2s var(--ease);
  }
  .selected .shape {
    width: 20px;
    height: 20px;
    border-radius: 6px;
    background: var(--accent);
  }
  .cross {
    position: relative;
    display: flex;
    color: white;
  }
</style>
