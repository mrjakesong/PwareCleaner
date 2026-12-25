<!-- The Updates page (Views/AppsUpdaterView/AppsUpdaterView.swift): the apps by source in a
     sidebar (GenericSidebarListView), the details of the one chosen, and the toolbar: Console,
     Update All, Refresh or Stop, and the Hidden panel. -->
<script lang="ts">
  import { untrack } from "svelte";
  import Symbol from "../lib/Symbol.svelte";
  import SectionHeader from "../apps/SectionHeader.svelte";
  import { api, type UpdateRow as Row, type UpdateSource } from "../lib/api";
  import { consoleState, toggleConsole } from "../lib/console.svelte";
  import { fuzzySearch } from "../lib/fuzzy";
  import { t } from "../lib/i18n.svelte";
  import { popupAt } from "../lib/menu";
  import { getPref, jsonFromBytes, pref } from "../lib/prefs.svelte";
  import { appState } from "../state.svelte";
  import UpdateRow from "./UpdateRow.svelte";
  import UpdateDetail from "./UpdateDetail.svelte";
  import UpdaterPanel from "./UpdaterPanel.svelte";
  import { allRows, displaySettings, scan, sourcesSettings, totalUpdateCount, updater } from "./updaterState.svelte";

  const sidebarWidth = pref("settings.general.sidebarWidthGeneric");
  const scrollIndicators = pref("settings.interface.scrollIndicators");
  let search = $state("");
  let selectedId = $state<string | null>(null);
  let panel = $state(false);

  const rows = $derived(allRows());
  const selected = $derived(rows.find((r) => r.id === selectedId) ?? null);
  // The app shown left the list (updated, hidden): nothing is shown.
  $effect(() => {
    if (selectedId !== null && !rows.some((r) => r.id === selectedId)) selectedId = null;
  });

  interface Category {
    title: string;
    source: UpdateSource;
    initiallyExpanded: boolean;
    scanning: boolean;
  }

  const categories = $derived.by((): Category[] => {
    const sources = sourcesSettings();
    const display = displaySettings();
    const scanning = updater.state.scanningSources;
    const list: Category[] = [];
    if (sources.appStore.enabled) list.push({ title: "App Store", source: "App Store", initiallyExpanded: true, scanning: scanning.includes("App Store") });
    if (sources.homebrew.enabled) list.push({ title: "Homebrew", source: "Homebrew", initiallyExpanded: true, scanning: scanning.includes("Homebrew") });
    if (sources.sparkle.enabled) list.push({ title: "Sparkle", source: "Sparkle", initiallyExpanded: true, scanning: scanning.includes("Sparkle") });
    if (display.showCurrent) list.push({ title: t("Current"), source: "Current", initiallyExpanded: false, scanning: false });
    if (display.showUnsupported) list.push({ title: t("Unsupported"), source: "Unsupported", initiallyExpanded: false, scanning: false });
    return list;
  });

  const filtered = $derived(search === "" ? rows : fuzzySearch(rows, search, (r) => r.app.appName));

  /** `CategorizedListView`: sources with apps first, then a divider, then the empty ones and
   * Current and Unsupported. */
  const sections = $derived.by(() => {
    const below = new Set([t("Unsupported"), t("Current")]);
    const all = categories.map((c) => ({ ...c, items: filtered.filter((r) => r.source === c.source) }));
    const above = all.filter((c) => c.items.length > 0 && !below.has(c.title));
    const rest = all.filter((c) => c.items.length === 0 || below.has(c.title));
    return { above, rest };
  });

  // Folded categories, kept by title (settings.updater.collapsedCategories), as in Swift.
  const collapsed = $derived(new Set(jsonFromBytes<string[]>(getPref("settings.updater.collapsedCategories"), [])));
  function saveCollapsed(next: Set<string>) {
    void api.prefsSetJsonData("settings.updater.collapsedCategories", [...next]);
  }
  // `initializeCollapseState`: a category folded at first is folded once.
  $effect(() => {
    const folded = untrack(() => collapsed);
    const missing = categories.filter((c) => !c.initiallyExpanded && !folded.has(c.title));
    if (missing.length > 0) saveCollapsed(new Set([...folded, ...missing.map((c) => c.title)]));
  });
  function toggleCategory(title: string) {
    const next = new Set(collapsed);
    if (next.has(title)) next.delete(title);
    else next.add(title);
    saveCollapsed(next);
  }

  // The page opened: the scan of launch is used, or one is made (`.task`).
  $effect(() => {
    untrack(() => {
      if (updater.state.lastScan === null && !updater.state.scanning) void scan();
    });
  });

  // Tools › Refresh (`UpdaterViewShouldRefresh`).
  const refreshAtMount = untrack(() => appState.refresh.updater);
  $effect(() => {
    if (appState.refresh.updater !== refreshAtMount) untrack(() => void scan(null, true));
  });

  const updatable = $derived(rows.filter((r) => r.source !== "Unsupported" && r.source !== "Current"));
  const count = $derived(totalUpdateCount());
  const progress = $derived(updater.state.totalToUpdate > 0 ? updater.state.completedUpdates / updater.state.totalToUpdate : 0);

  // Resizing by the trailing edge (220 to 350 points).
  let dragStart: { x: number; width: number } | undefined;
  function startResize(event: PointerEvent) {
    if (event.button !== 0) return;
    dragStart = { x: event.clientX, width: sidebarWidth.value };
    (event.currentTarget as Element).setPointerCapture(event.pointerId);
  }
  function resize(event: PointerEvent) {
    if (!dragStart) return;
    sidebarWidth.value = Math.max(220, Math.min(350, dragStart.width + (event.clientX - dragStart.x)));
  }
  function endResize() {
    dragStart = undefined;
  }
  function resetMenu(event: MouseEvent) {
    popupAt(event, [{ text: t("Reset Size"), action: () => (sidebarWidth.value = 265) }]);
  }
</script>

<div class="toolbar-group control-capsule">
  <button title={t("Toggle console output")} aria-label={t("Console")} onclick={toggleConsole}>
    <Symbol name={consoleState.show ? "terminal.fill" : "terminal"} size={14} />
  </button>
  <button
    class="update-all"
    title={updater.state.updatingAll ? t("Updating apps...") : t("Update all available apps")}
    aria-label={t("Update All")}
    disabled={updatable.length === 0 || updater.state.scanningSources.length > 0 || updater.state.updatingAll}
    onclick={() => void api.updaterUpdateAll()}
  >
    {#if updater.state.updatingAll}
      <span class="ring" style:--progress={progress}></span>
      <span class="badge-text monospaced-digits">{updater.state.completedUpdates}/{updater.state.totalToUpdate}</span>
    {:else}
      <Symbol name="arrow.down.circle" size={14} />
      {#if count > 0}<span class="badge monospaced-digits">{count}</span>{/if}
    {/if}
  </button>
  {#if updater.state.scanning}
    <button title={t("Stop checking for updates")} aria-label={t("Stop")} onclick={() => void api.updaterCancelScan()}>
      <Symbol name="stop.circle" size={14} />
    </button>
  {:else}
    <button title={t("Scan for app updates")} aria-label={t("Refresh")} onclick={() => void scan(null, true)}>
      <Symbol name="arrow.counterclockwise" size={14} />
    </button>
  {/if}
  <button title={t("Show hidden updates")} aria-label={t("Hidden")} onclick={() => (panel = !panel)}>
    <Symbol name="sidebar.trailing" size={14} />
  </button>
</div>

<div class={["layout", { dimmed: panel }]}>
  <div class="sidebar" style:width="{sidebarWidth.value}px">
    <div class="glass">
      {#if rows.length === 0}
        <div class="empty callout">
          {#if updater.state.scanning}
            <span class="spinner" role="progressbar"></span>
            <span>{t("Loading...")}</span>
          {:else}
            <span>{t("No apps to update")}</span>
          {/if}
        </div>
      {:else}
        <div class="search control-capsule">
          <span class="secondary"><Symbol name="magnifyingglass" size={13} /></span>
          <input bind:value={search} placeholder={t("Search...")} spellcheck="false" aria-label={t("Search...")} />
          {#if search !== ""}
            <button class="secondary" onclick={() => (search = "")} aria-label={t("Clear text")} title={t("Clear text")}>
              <Symbol name="xmark.circle.fill" size={13} />
            </button>
          {/if}
        </div>
        {#if search !== "" && filtered.length === 0}
          <p class="callout secondary no-results">{t("No matching apps")}</p>
        {/if}
        <div class={["list", { "no-indicators": !scrollIndicators.value }]}>
          {#snippet section(category: Category & { items: Row[] }, top: boolean)}
            <div class={["section", { spaced: !top }]}>
              <div class="section-header">
                <SectionHeader title={category.title} count={category.items.length} ontoggle={() => toggleCategory(category.title)} />
                {#if category.scanning}<span class="spinner tiny" role="progressbar"></span>{/if}
              </div>
              {#if !collapsed.has(category.title)}
                {#each category.items as row (row.id)}
                  <UpdateRow {row} selected={selectedId === row.id} onselect={() => (selectedId = selectedId === row.id ? null : row.id)} />
                {/each}
              {/if}
            </div>
          {/snippet}
          {#each sections.above as category, index (category.title)}
            {@render section(category, index === 0)}
          {/each}
          {#if sections.above.length > 0 && sections.rest.length > 0}
            <div class="divider"></div>
          {/if}
          {#each sections.rest as category, index (category.title)}
            {@render section(category, index === 0 && sections.above.length > 0)}
          {/each}
        </div>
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
  </div>
  <div class="details">
    {#if selected}
      <UpdateDetail row={selected} />
    {:else}
      <div class="empty title2">{t("Select an app to view details")}</div>
    {/if}
  </div>
</div>

{#if panel}
  <UpdaterPanel onclose={() => (panel = false)} />
{/if}

<style>
  .toolbar-group button {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    min-width: 30px;
    height: 28px;
    border-radius: 14px;
  }
  .toolbar-group button:hover:not(:disabled) {
    background: color-mix(in srgb, var(--primary-text) 10%, transparent);
  }
  .toolbar-group button:disabled {
    opacity: 0.5;
  }
  .badge {
    position: absolute;
    top: -2px;
    right: -4px;
    min-width: 16px;
    height: 16px;
    padding: 0 4px;
    border-radius: 8px;
    font-size: 10px;
    line-height: 16px;
    color: white;
    background: var(--red);
  }
  .badge-text {
    font-size: 10px;
  }
  .ring {
    width: 20px;
    height: 20px;
    border-radius: 50%;
    background:
      radial-gradient(closest-side, var(--secondary-bg) 62%, transparent 65%),
      conic-gradient(var(--accent) calc(var(--progress) * 100%), color-mix(in srgb, var(--primary-text) 15%, transparent) 0);
  }
  .layout {
    display: flex;
    height: 100%;
    transition: opacity 0.35s var(--ease);
  }
  .layout.dimmed {
    opacity: 0.5;
  }
  .sidebar {
    flex: none;
    position: relative;
    margin: 8px 0 8px 8px;
  }
  /* ifGlassMain: a glass panel with rounded corners. */
  .glass {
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
  :global(html[data-glass="clear"]) .glass {
    background: color-mix(in srgb, var(--secondary-bg) 25%, transparent);
    backdrop-filter: blur(12px) saturate(1.3);
  }
  .search {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: calc(var(--titlebar-height) - 8px) 16px 16px;
    padding: 6px 10px;
  }
  .search input {
    flex: 1;
    min-width: 0;
    border: none;
    outline: none;
    background: transparent;
    -webkit-user-select: text;
    user-select: text;
  }
  .search input::placeholder,
  .secondary {
    color: var(--secondary-text);
  }
  .search button {
    display: flex;
  }
  .no-results {
    margin: 0 0 8px;
    text-align: center;
  }
  .list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 0 5px 5px;
  }
  .list.no-indicators {
    scrollbar-width: none;
  }
  .list.no-indicators::-webkit-scrollbar {
    display: none;
  }
  .section.spaced {
    padding-top: 5px;
  }
  .section-header {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0 5px;
  }
  .divider {
    height: 1px;
    margin: 10px;
    background: color-mix(in srgb, var(--primary-text) 10%, transparent);
  }
  .resize {
    position: absolute;
    top: 0;
    bottom: 0;
    right: -5px;
    width: 10px;
    cursor: col-resize;
  }
  .details {
    flex: 1;
    min-width: 0;
    position: relative;
  }
  .empty {
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    color: var(--secondary-text);
  }
  .callout {
    font-size: var(--font-callout);
  }
  .title2 {
    font-size: var(--font-title2);
  }
  .spinner {
    width: 20px;
    height: 20px;
    border-radius: 50%;
    border: 3px solid color-mix(in srgb, var(--primary-text) 15%, transparent);
    border-top-color: var(--secondary-text);
    animation: spin 0.9s linear infinite;
  }
  .spinner.tiny {
    width: 10px;
    height: 10px;
    border-width: 2px;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
