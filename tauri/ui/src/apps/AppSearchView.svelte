<!-- The app list of the sidebar (port of Views/AppsView/AppSearchView.swift): search, list or
     grid (wider than 316 points), and the edge to drag to resize it. -->
<script lang="ts">
  import { t } from "../lib/i18n.svelte";
  import { fuzzySearch } from "../lib/fuzzy";
  import { popupAt } from "../lib/menu";
  import { getPref, pref } from "../lib/prefs.svelte";
  import type { AppRow } from "../lib/api";
  import { appState, loadApps, loadMacOSApps } from "../state.svelte";
  import SearchBar from "./SearchBar.svelte";
  import AppsList from "./AppsList.svelte";
  import { sortApps } from "./sorting";

  let search = $state("");
  const sidebarWidth = pref("settings.general.sidebarWidth");
  const showProtected = pref("settings.protection.showProtected");

  $effect(() => {
    if (!appState.appsLoaded) void loadApps();
  });
  $effect(() => {
    if (showProtected.value) {
      if (appState.macOSApps.length === 0) void loadMacOSApps();
    } else {
      appState.macOSApps = [];
    }
  });
  $effect(() => {
    appState.isGridMode = sidebarWidth.value > 316;
  });

  /** The apps of the list: protected ones only when Settings > General asks to show them. */
  const listedApps = $derived.by(() => {
    let apps: AppRow[] = appState.apps;
    if (showProtected.value) {
      const paths = new Set(apps.map((a) => a.path));
      apps = [...apps, ...appState.macOSApps.filter((a) => !paths.has(a.path))];
    }
    return apps.filter((a) => a.protection === "none" || showProtected.value);
  });

  const filteredApps = $derived(
    sortApps(search === "" ? listedApps : fuzzySearch(listedApps, search, (a) => a.name), getPref("settings.general.selectedSortAppsList")),
  );

  // Resizing by the trailing edge.
  let dragStart: { x: number; width: number } | undefined;

  function maxWidth(): number {
    const user = filteredApps.filter((a) => !a.system).length;
    const system = filteredApps.filter((a) => a.system).length;
    const columns = Math.min(5, Math.max(1, Math.max(user, system)));
    const ideal = columns * 120 + (columns - 1) * 5 + 50;
    return Math.max(400, Math.min(640, ideal));
  }

  function startResize(event: PointerEvent) {
    if (event.button !== 0) return;
    dragStart = { x: event.clientX, width: sidebarWidth.value };
    (event.currentTarget as Element).setPointerCapture(event.pointerId);
  }
  function resize(event: PointerEvent) {
    if (!dragStart) return;
    const width = dragStart.width + (event.clientX - dragStart.x);
    sidebarWidth.value = Math.max(240, Math.min(maxWidth(), width));
  }
  function endResize() {
    dragStart = undefined;
  }
  function resetMenu(event: MouseEvent) {
    popupAt(event, [{ text: t("Reset Size"), action: () => (sidebarWidth.value = 265) }]);
  }
</script>

<div class="panel">
  {#if appState.appsLoaded && appState.apps.length === 0}
    <div class="empty callout">{t("No apps found")}</div>
  {:else}
    <div class="search">
      <SearchBar bind:search />
    </div>
    {#if filteredApps.length > 0}
      <div class="list">
        <AppsList apps={filteredApps} grid={appState.isGridMode} />
      </div>
    {:else if appState.appsLoaded}
      <div class="empty title2">{t("No results")}</div>
    {/if}
  {/if}
  <div
    class="resize"
    role="separator"
    aria-orientation="vertical"
    title={t("Right click to reset size")}
    onpointerdown={startResize}
    onpointermove={resize}
    onpointerup={endResize}
    oncontextmenu={resetMenu}
  ></div>
</div>

<style>
  /* ifGlassMain on macOS 26 and later: a glass panel with rounded corners. */
  .panel {
    position: relative;
    height: 100%;
    display: flex;
    flex-direction: column;
    border-radius: 20px;
    background: color-mix(in srgb, var(--secondary-bg) 55%, transparent);
    backdrop-filter: blur(30px) saturate(1.6);
    box-shadow:
      inset 0 0 0 1px color-mix(in srgb, var(--primary-text) 10%, transparent),
      0 4px 16px rgb(0 0 0 / 0.08);
  }
  /* The Clear variant lets more of the window through (`.glassEffect(.clear)`). */
  :global(html[data-glass="clear"]) .panel {
    background: color-mix(in srgb, var(--secondary-bg) 25%, transparent);
    backdrop-filter: blur(12px) saturate(1.3);
  }
  .search {
    /* Under the window's buttons, which sit over the top of the panel. */
    padding: calc(var(--titlebar-height) - 8px) 16px 24px;
  }
  .list {
    flex: 1;
    min-height: 0;
    padding: 0 5px 5px;
  }
  .empty {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--secondary-text);
  }
  .callout {
    font-size: var(--font-callout);
  }
  .title2 {
    font-size: var(--font-title2);
  }
  .resize {
    position: absolute;
    top: 0;
    bottom: 0;
    right: -5px;
    width: 10px;
    cursor: col-resize;
    z-index: 5;
  }
</style>
