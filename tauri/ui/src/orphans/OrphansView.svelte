<!-- The orphaned files page (port of Views/ZombieView/ZombieView.swift): the search, which fills
     the list as it goes, the list (simple or by category) with its "Safe to delete" items, the
     buttons of the toolbar, the sidebar of excluded paths, and the actions on the ticked items
     (exclude, link to an app, delete). -->
<script lang="ts">
  import { closeConsole, consoleLine } from "../lib/console.svelte";
  import ConsoleButton from "../lib/ConsoleButton.svelte";
  import { onDestroy, onMount, untrack } from "svelte";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import Symbol from "../lib/Symbol.svelte";
  import { closesOnEscape } from "../lib/escape";
  import { api, type Excluded, type OrphanRow } from "../lib/api";
  import { language, t } from "../lib/i18n.svelte";
  import { popupBelow } from "../lib/menu";
  import { showFailure } from "../lib/failure";
  import { getPref, pref } from "../lib/prefs.svelte";
  import { confirmedRemoval } from "../lib/removal";
  import { appState, loadApps } from "../state.svelte";
  import { updateUndoItems } from "../appMenu";
  import FileCategoryView from "../files/FileCategoryView.svelte";
  import InfoButton from "../files/InfoButton.svelte";
  import { SORT_OPTIONS, groupFiles, relativeTime } from "../files/fileList";
  import OrphanItem from "./OrphanItem.svelte";
  import OrphansSidebar from "./OrphansSidebar.svelte";
  import { filterOrphans, isSafeOrphan, sortOrphans } from "./orphanList";

  const sort = pref("settings.general.selectedSort");
  const viewMode = pref("settings.interface.zombieListViewMode");
  const warningShown = pref("settings.general.leftoverWarning");
  const scrollIndicators = pref("settings.interface.scrollIndicators");
  const safeDays = $derived(getPref("settings.orphans.safeAfterDays"));

  let rows = $state<OrphanRow[]>([]);
  let selected = $state(new Set<string>());
  let scanning = $state(false);
  let scanError = $state<string | null>(null);
  let search = $state("");
  let infoSidebar = $state(false);
  let collapsed = $state(new Set<string>());
  let lastRefresh = $state<number | null>(null);
  let now = $state(Date.now());
  let trashError = $state<{ noFullDiskAccess: boolean } | null>(null);
  let removing = $state(false);
  let showWarning = $state(!getPref("settings.general.leftoverWarning"));
  let excluded = $state<Excluded[]>([]);
  let sizeTexts = $state(new Map<number, string>());
  let actionsButton: HTMLButtonElement | undefined = $state();
  /** The number of the search running; events of earlier ones are ignored. */
  let run = 0;

  const sortOption = $derived(SORT_OPTIONS.find((o) => o.id === sort.value) ?? SORT_OPTIONS[0]!);
  const visible = $derived(filterOrphans(sortOrphans(rows, sortOption.id, language()), search, language()));
  const groups = $derived(groupFiles(visible));
  const visibleSize = $derived(visible.reduce((sum, r) => sum + r.size, 0));
  const safe = $derived(visible.filter((r) => isSafeOrphan(r, safeDays, now)));
  /** "Select All" never ticks personal folders, shared data or loose matches (`excludingUserContent`). */
  const automatic = $derived(visible.filter((r) => r.warning === null));
  const allAutomaticSelected = $derived(automatic.every((r) => selected.has(r.path)));

  $effect(() => {
    const wanted = [visibleSize, ...groups.map((g) => g.totalSize)].filter((s) => !sizeTexts.has(s));
    if (wanted.length === 0) return;
    api
      .formatSizes(wanted)
      .then((texts) => {
        const next = new Map(sizeTexts);
        wanted.forEach((size, index) => next.set(size, texts[index] ?? ""));
        sizeTexts = next;
      })
      .catch(() => {});
  });
  const sizeText = (size: number) => sizeTexts.get(size) ?? "";

  function startSearch() {
    consoleLine("Orphans", "Starting orphan file search...");
    run = Date.now();
    rows = [];
    selected = new Set();
    scanError = null;
    scanning = true;
    api.startOrphanSearch(run).catch((error: unknown) => {
      scanning = false;
      scanError = String(error);
    });
  }

  function stopSearch() {
    consoleLine("Orphans", "Stopping orphan search...");
    void api.stopOrphanSearch();
    scanning = false;
    consoleLine("Orphans", "✓ Orphan search stopped");
  }

  async function loadExcluded() {
    excluded = await api.orphanExclusions().catch(() => excluded);
  }

  const unlisten: UnlistenFn[] = [];
  let timer: ReturnType<typeof setInterval> | undefined;
  onMount(async () => {
    timer = setInterval(() => (now = Date.now()), 1000);
    if (!appState.appsLoaded) void loadApps().catch(() => {});
    void loadExcluded();
    unlisten.push(
      await listen<{ run: number; rows: OrphanRow[] }>("orphans-found", (event) => {
        if (event.payload.run !== run) return;
        const known = new Set(rows.map((r) => r.path));
        rows = [...rows, ...event.payload.rows.filter((r) => !known.has(r.path))];
      }),
      await listen<{ run: number; count: number; stopped: boolean; error: string | null }>("orphans-done", (event) => {
        if (event.payload.run !== run) return;
        scanning = false;
        scanError = event.payload.error;
        lastRefresh = Date.now();
        if (event.payload.error) consoleLine("Orphans", `✗ ${event.payload.error}`);
        else if (!event.payload.stopped) consoleLine("Orphans", "✓ Completed orphan file search");
      }),
    );
    // The search starts once the "Important" note is closed.
    if (!showWarning) startSearch();
  });
  onDestroy(() => {
    clearInterval(timer);
    unlisten.forEach((u) => u());
    // Back on the page, the search starts again: the one running is of no use.
    if (scanning) void api.stopOrphanSearch();
  });

  // Tools › Refresh, or items put back by Undo Removal (`ZombieViewShouldRefresh`).
  const refreshAtMount = untrack(() => appState.refresh.orphans);
  $effect(() => {
    if (appState.refresh.orphans !== refreshAtMount) untrack(() => startSearch());
  });

  /** The "Important" note of the first time: the search starts once it is closed. */
  function closeWarning() {
    warningShown.value = true;
    showWarning = false;
    startSearch();
  }
  $effect(() => {
    if (showWarning) return closesOnEscape(closeWarning);
  });

  /** A box of the list: only a visible item can be ticked. */
  function toggle(row: OrphanRow) {
    const next = new Set(selected);
    if (next.has(row.path)) next.delete(row.path);
    else if (visible.some((r) => r.path === row.path)) next.add(row.path);
    selected = next;
  }

  function toggleAll() {
    if (allAutomaticSelected) selected = new Set();
    else selected = new Set([...selected, ...automatic.map((r) => r.path)]);
  }

  function toggleCategory(groupRows: OrphanRow[], allSelected: boolean) {
    const next = new Set(selected);
    if (allSelected) {
      for (const r of groupRows) next.delete(r.path);
    } else {
      for (const r of groupRows) if (r.warning === null) next.add(r.path);
    }
    selected = next;
  }

  function toggleCollapsed(id: string) {
    const next = new Set(collapsed);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    collapsed = next;
  }

  function cycleSort() {
    const index = SORT_OPTIONS.findIndex((o) => o.id === sortOption.id);
    sort.value = SORT_OPTIONS[(index + 1) % SORT_OPTIONS.length]!.id;
  }

  /** Takes items off the list and out of the selection. */
  function drop(paths: string[]) {
    const gone = new Set(paths);
    rows = rows.filter((r) => !gone.has(r.path));
    selected = new Set([...selected].filter((p) => !gone.has(p)));
  }

  async function excludeItems(paths: string[]) {
    try {
      await api.excludeOrphans(paths);
      drop(paths);
    } catch (error) {
      await showFailure(error);
    }
    void loadExcluded();
  }

  async function linkItems(appPath: string, paths: string[], link: boolean) {
    try {
      await api.linkOrphans(appPath, paths, link);
      if (link) drop(paths);
      else rows = rows.map((r) => (paths.includes(r.path) ? { ...r, linkedApp: null } : r));
    } catch (error) {
      await showFailure(error);
    }
    void loadExcluded();
  }

  async function restore(path: string) {
    const row = await api.restoreOrphan(path).catch(async (error: unknown) => {
      await showFailure(error);
      return null;
    });
    if (row && !rows.some((r) => r.path === row.path)) rows = [...rows, row];
    void loadExcluded();
  }

  function showActions(event: MouseEvent) {
    event.stopPropagation();
    if (!actionsButton) return;
    const items = [...selected];
    void popupBelow(actionsButton, [
      { text: t("Exclude %lld Selected", items.length), action: () => void excludeItems(items) },
      {
        text: t("Link Selected to App"),
        submenu: appState.apps.map((app) => ({ text: app.name, action: () => void linkItems(app.path, items, true) })),
      },
    ]);
  }

  /** `handleUninstallAction`. Only the items that left their place leave the list. */
  async function deleteSelected() {
    if (removing || !(await confirmedRemoval())) return;
    removing = true;
    const count = selected.size;
    consoleLine("Orphans", `Starting deletion of ${count} orphaned file(s)...`);
    try {
      const result = await api.removeOrphans([...selected]);
      void updateUndoItems();
      drop(result.gone);
      if (!result.error) consoleLine("Orphans", `✓ Completed deletion of ${result.gone.length} orphaned file(s)`);
      // After a failure, what could not be removed stays ticked (`drop`), ready to be tried again.
      if (!result.error) selected = new Set();
      trashError = result.error ? { noFullDiskAccess: result.noFullDiskAccess } : null;
    } catch (error) {
      console.error(error);
      trashError = { noFullDiskAccess: false };
    } finally {
      removing = false;
    }
  }

  function trashErrorText(noFullDiskAccess: boolean): string {
    let text = t("A trash error has occurred, please open the debug window(⌘+D) to see what went wrong or try again");
    if (noFullDiskAccess) {
      text += "\n\n" + t("PwareCleaner does not have Full Disk Access: macOS blocks moving app data folders (such as ~/Library/Containers) without it. Grant it in System Settings > Privacy & Security > Full Disk Access, then relaunch PwareCleaner.");
    }
    return text;
  }
</script>

<div class="toolbar-group control-capsule">
  <ConsoleButton />
  <button
    onclick={() => (viewMode.value = viewMode.value === "Simple" ? "Categorized" : "Simple")}
    title={viewMode.value === "Simple" ? t("Switch to categorized view") : t("Switch to simple view")}
    aria-label={viewMode.value === "Simple" ? t("Switch to categorized view") : t("Switch to simple view")}
  >
    <Symbol name={viewMode.value === "Simple" ? "list.bullet" : "checklist"} size={14} />
  </button>
  <button
    onclick={cycleSort}
    title={t("Sort by %@. Click to cycle through options", t(sortOption.title))}
    aria-label={t("Sort by %@. Click to cycle through options", t(sortOption.title))}
  >
    <Symbol name={sortOption.icon} size={14} />
  </button>
  {#if scanning}
    <button onclick={stopSearch} title={t("Stop")} aria-label={t("Stop")}>
      <Symbol name="stop.circle" size={14} />
    </button>
  {:else}
    <button onclick={startSearch} title={t("Refresh")} aria-label={t("Refresh")}>
      <Symbol name="arrow.counterclockwise" size={14} />
    </button>
  {/if}
  <button
    onclick={() => {
      closeConsole();
      infoSidebar = !infoSidebar;
    }}
    title={t("See details")}
    aria-label={t("Info")}
  >
    <Symbol name="sidebar.trailing" size={14} />
  </button>
</div>

<div class="view">
  <div class={["list-area", { dimmed: infoSidebar }]}>
    <div class="search control-capsule">
      <span class="secondary"><Symbol name="magnifyingglass" size={13} /></span>
      <input bind:value={search} placeholder={t("Search...")} spellcheck="false" aria-label={t("Search...")} />
      {#if search !== ""}
        <button class="secondary" onclick={() => (search = "")} aria-label={t("Clear text")} title={t("Clear text")}>
          <Symbol name="xmark.circle.fill" size={13} />
        </button>
      {/if}
    </div>

    <div class="stats">
      <span class="monospaced-digits">{t("%lld files", visible.length)}</span>
      {#if !scanning && safe.length > 0}
        <button
          class="safe-button"
          onclick={() => (selected = new Set(safe.map((r) => r.path)))}
          title={t("Select only the orphaned items with no activity for at least %lld days.", safeDays)}
        >
          <Symbol name="checkmark.seal.fill" size={10} />
          {t("Select safe items (%lld)", safe.length)}
        </button>
      {/if}
      {#if scanning}
        <span>{t("Scanning...")}</span>
        <span class="mini-spinner" role="progressbar" aria-label={t("Scanning...")}></span>
      {/if}
      <span class="spacer"></span>
      {#if lastRefresh !== null}
        <span class="monospaced-digits">{t("Updated %@", relativeTime(lastRefresh, now, language()))}</span>
      {/if}
    </div>

    {#if visible.length === 0 && !scanning}
      <div class="empty">
        {#if scanError}
          <!-- The Swift app said "No orphaned files found" when the search could not run. -->
          <p class="title2">{t("Orphan search not run: the list of installed apps could not be loaded")}</p>
          <p class="callout">{scanError}</p>
        {:else}
          <p class="title2">{t("No orphaned files found")}</p>
          <p class="callout">{t("Sentinel Monitor found no orphaned files")}</p>
        {/if}
      </div>
    {:else}
      <div class={["scroll", { "no-indicators": !scrollIndicators.value }]}>
        {#snippet item(row: OrphanRow)}
          <OrphanItem
            {row}
            selected={selected.has(row.path)}
            apps={appState.apps}
            {safeDays}
            {now}
            ontoggle={() => toggle(row)}
            onlink={(appPath, link) => void linkItems(appPath, [row.path], link)}
            onexclude={() => void excludeItems([row.path])}
          />
        {/snippet}
        {#if viewMode.value === "Simple"}
          <div role="list">
            {#each visible as row, index (row.path)}
              {@render item(row)}
              {#if index < visible.length - 1}<div class="divider"></div>{/if}
            {/each}
          </div>
        {:else}
          <div class="groups">
            {#each groups as group, index (group.category.id)}
              <FileCategoryView
                {group}
                sizeText={sizeText(group.totalSize)}
                expanded={!collapsed.has(group.category.id)}
                {selected}
                ontoggleexpand={() => toggleCollapsed(group.category.id)}
                ontoggleselection={(all) => toggleCategory(group.files, all)}
                ontoggle={toggle}
                {item}
              />
              {#if index < groups.length - 1}<div class="divider group-divider"></div>{/if}
            {/each}
          </div>
        {/if}
        <div class="bottom-space"></div>
      </div>
    {/if}

    {#if trashError}
      <div class="trash-error">
        <InfoButton text={trashErrorText(trashError.noFullDiskAccess)} color="var(--orange)" label={t("View Error")} warning>
          {#snippet extra()}
            {#if appState.fullDiskAccess === false}
              <button class="accent" onclick={() => void api.openFullDiskAccessSettings()}>{t("Open Full Disk Access Settings")}</button>
            {/if}
          {/snippet}
        </InfoButton>
      </div>
    {/if}
  </div>

  {#if selected.size > 0}
    <div class="actions control-capsule">
      <button class="accent" onclick={toggleAll}>{allAutomaticSelected ? t("Deselect All") : t("Select All")}</button>
      <span class="separator"></span>
      <button
        bind:this={actionsButton}
        class="accent"
        onclick={showActions}
      >
        {t("Actions")}
      </button>
      <span class="separator"></span>
      <button class="accent delete" onclick={() => void deleteSelected()} disabled={removing}>
        <Symbol name="trash" size={13} />
        {t("Delete %lld Selected", selected.size)}
      </button>
    </div>
  {/if}

  {#if infoSidebar}
    <OrphansSidebar
      totalText={sizeText(visibleSize)}
      selectedCount={selected.size}
      totalCount={visible.length}
      {excluded}
      apps={appState.apps}
      onrestore={(path) => void restore(path)}
      onclose={() => (infoSidebar = false)}
    />
  {/if}
</div>

{#if showWarning}
  <div class="sheet-backdrop">
    <div class="sheet" role="dialog" aria-modal="true" aria-labelledby="orphans-warning-title">
      <h3 id="orphans-warning-title">{t("Important")}</h3>
      <div class="sheet-divider"></div>
      <p>
        {t("Orphaned file search is not 100% accurate as it doesn't have any uninstalled app bundles to check against for file exclusion. This does a best guess search for files/folders and excludes the ones that have overlap with your currently installed applications. Please confirm files marked for deletion really do belong to uninstalled applications.")}
      </p>
      <button class="sheet-button" title={t("Dismiss")} onclick={closeWarning}>
        <Symbol name="x.circle.fill" size={13} />
        {t("Close")}
      </button>
    </div>
  </div>
{/if}

<style>
  .toolbar-group button {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 30px;
    height: 28px;
    border-radius: 14px;
  }
  .toolbar-group button:hover {
    background: color-mix(in srgb, var(--primary-text) 10%, transparent);
  }
  .view {
    position: relative;
    height: 100%;
    display: flex;
    flex-direction: column;
    padding-top: 52px;
  }
  .list-area {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    padding: 0 20px;
    transition: opacity 0.35s var(--ease);
  }
  .list-area.dimmed {
    opacity: 0.5;
  }
  .search {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 5px;
    padding: 8px 12px;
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
  .secondary {
    display: flex;
  }
  .stats {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 16px 0;
    font-size: var(--font-caption);
    color: var(--secondary-text);
  }
  .spacer {
    flex: 1;
  }
  .safe-button {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: var(--font-caption);
    color: var(--green);
  }
  .mini-spinner {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    border: 2px solid color-mix(in srgb, var(--primary-text) 15%, transparent);
    border-top-color: var(--secondary-text);
    animation: spin 0.9s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  .empty {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    color: var(--secondary-text);
    text-align: center;
  }
  .empty p {
    margin: 0;
  }
  .title2 {
    font-size: var(--font-title2);
  }
  .callout {
    font-size: var(--font-callout);
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }
  .scroll.no-indicators {
    scrollbar-width: none;
  }
  .scroll.no-indicators::-webkit-scrollbar {
    display: none;
  }
  .groups {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .divider {
    height: 1px;
    background: color-mix(in srgb, var(--primary-text) 10%, transparent);
  }
  .group-divider {
    margin: 4px 0;
  }
  .bottom-space {
    height: 70px;
  }
  .trash-error {
    display: flex;
    justify-content: flex-end;
    padding-bottom: 16px;
  }
  .actions {
    position: absolute;
    left: 50%;
    bottom: 16px;
    transform: translateX(-50%);
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 14px;
    z-index: 30;
    /* Placed at left: 50%, the bar is laid out in the half that remains: without this its
       texts wrap long before it reaches the edges of the page. */
    white-space: nowrap;
  }
  .actions button {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 2px 4px;
  }
  .accent {
    color: var(--accent);
  }
  .delete:disabled {
    opacity: 0.5;
  }
  .separator {
    width: 1px;
    height: 10px;
    background: color-mix(in srgb, var(--primary-text) 20%, transparent);
  }
  .sheet-backdrop {
    position: fixed;
    inset: 0;
    z-index: 200;
    display: flex;
    justify-content: center;
    align-items: flex-start;
    background: rgb(0 0 0 / 0.15);
  }
  .sheet {
    width: 400px;
    min-height: 250px;
    margin-top: var(--titlebar-height);
    padding: 15px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    border-radius: 12px;
    background: color-mix(in srgb, var(--secondary-bg) 92%, transparent);
    backdrop-filter: blur(30px);
    box-shadow: 0 12px 40px rgb(0 0 0 / 0.35);
  }
  .sheet h3 {
    margin: 0;
    font-size: var(--font-body);
    font-weight: 600;
  }
  .sheet-divider {
    align-self: stretch;
    height: 1px;
    background: color-mix(in srgb, var(--primary-text) 10%, transparent);
  }
  .sheet p {
    flex: 1;
    display: flex;
    align-items: center;
    margin: 0;
    font-size: var(--font-subheadline);
    text-align: center;
  }
  .sheet-button {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 12px;
    border-radius: 8px;
    background: color-mix(in srgb, var(--primary-text) 8%, transparent);
  }
</style>
