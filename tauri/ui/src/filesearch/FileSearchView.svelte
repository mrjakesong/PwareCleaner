<!-- The File Search page (port of Views/FileSearchView.swift): the disk or folder searched, the
     kind of items, four options and the filters; the items found in a table, with Open, Rename
     and Delete, the path of the item selected and a quick filter. -->
<script lang="ts">
  import { consoleLine } from "../lib/console.svelte";
  import ConsoleButton from "../lib/ConsoleButton.svelte";
  import { onDestroy, onMount, untrack } from "svelte";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import Symbol from "../lib/Symbol.svelte";
  import { api } from "../lib/api";
  import { language, t } from "../lib/i18n.svelte";
  import { popupBelow, type MenuEntry } from "../lib/menu";
  import { showFailure } from "../lib/failure";
  import { pref } from "../lib/prefs.svelte";
  import { confirmedRemoval, isInside } from "../lib/removal";
  import { appState, loadVolumes } from "../state.svelte";
  import { updateUndoItems } from "../appMenu";
  import InfoButton from "../files/InfoButton.svelte";
  import FilterChip from "./FilterChip.svelte";
  import FilterSheet from "./FilterSheet.svelte";
  import PathBar from "./PathBar.svelte";
  import ResultsTable from "./ResultsTable.svelte";
  import {
    MODES,
    SEARCH_TYPES,
    elapsedText,
    filterId,
    sortedRows,
    type FilterKind,
    type SearchFilter,
    type SearchRow,
    type SearchType,
    type SortColumn,
  } from "./searchList";

  const scrollIndicators = pref("settings.interface.scrollIndicators");

  /** The items found, kept out of Svelte's reach (a disk holds hundreds of thousands); the
   * table is redrawn when `version` changes. */
  let all: SearchRow[] = [];
  let version = $state(0);
  let redrawPending = false;

  let root = $state("/");
  /** The name of the folder chosen; null for the startup disk. */
  let rootName = $state<string | null>(null);
  let searchType = $state<SearchType>("filesAndFolders");
  let includeSubfolders = $state(true);
  let includeHiddenFiles = $state(false);
  let caseSensitive = $state(false);
  let excludeSystemFolders = $state(true);
  let filters = $state<SearchFilter[]>([]);
  let searching = $state(false);
  let hasSearched = $state(false);
  let startTime = $state<number | null>(null);
  let elapsed = $state(0);
  let quickFilter = $state("");
  let sortColumn = $state<SortColumn>("name");
  let ascending = $state(true);
  let selected = $state.raw(new Set<string>());
  let editingPath = $state<string | null>(null);
  let dialog = $state<Exclude<FilterKind, "kind"> | null>(null);
  let folderSizes = $state.raw(new Map<string, number>());
  let sizeTexts = $state.raw(new Map<number, string>());
  /** The folders the search could not read: how many, and the first ones. */
  let unread = $state.raw<{ count: number; paths: string[] }>({ count: 0, paths: [] });
  /** Items removed from the list, brought back if Undo Removal puts them back. */
  let removedRows: SearchRow[] = [];

  let volumeButton: HTMLButtonElement | undefined = $state();
  let typeButton: HTMLButtonElement | undefined = $state();
  let filterButton: HTMLButtonElement | undefined = $state();

  let run = 0;
  let timer: ReturnType<typeof setInterval> | undefined;

  const count = $derived.by(() => {
    void version;
    return all.length;
  });
  const rows = $derived.by(() => {
    void version;
    return sortedRows(all, sortColumn, ascending, quickFilter, language());
  });
  /** The items ticked among those shown: the buttons act on them alone. The Swift page ticked
   * and deleted the items its quick filter hid too. */
  const ticked = $derived(selected.size === 0 ? [] : rows.filter((r) => selected.has(r.path)));
  const allTicked = $derived(rows.length > 0 && ticked.length === rows.length);
  const selectedRow = $derived(ticked.length === 1 ? ticked[0]! : null);
  const searchTypeOption = $derived(SEARCH_TYPES.find((s) => s.id === searchType) ?? SEARCH_TYPES[0]!);

  function redraw(now = false) {
    if (now) {
      version++;
      return;
    }
    if (redrawPending) return;
    redrawPending = true;
    // Sorting a long list again for every batch would hold the window.
    setTimeout(
      () => {
        redrawPending = false;
        version++;
      },
      all.length > 50_000 ? 1000 : 200,
    );
  }

  // The texts of sizes (ByteCountFormatter, file style, on the Rust side), asked for in groups.
  let wantedSizes = new Set<number>();
  function sizeText(size: number): string {
    const text = sizeTexts.get(size);
    if (text !== undefined) return text;
    if (wantedSizes.size === 0) {
      setTimeout(() => {
        const wanted = [...wantedSizes];
        wantedSizes = new Set();
        void api
          .formatSizes(wanted)
          .then((texts) => {
            const next = new Map(sizeTexts);
            wanted.forEach((s, i) => next.set(s, texts[i] ?? ""));
            sizeTexts = next;
          })
          .catch(() => {});
      });
    }
    wantedSizes.add(size);
    return "";
  }

  /** Folders shown are measured, twenty at a time (`SizeCell`). */
  const asked = new Set<string>();
  async function measure(paths: string[]) {
    const search = run;
    const fresh = paths.filter((p) => !asked.has(p));
    fresh.forEach((p) => asked.add(p));
    for (let index = 0; index < fresh.length; index += 20) {
      const chunk = fresh.slice(index, index + 20);
      const found = await api.itemSizes(chunk).catch(() => null);
      if (!found || search !== run) return;
      const next = new Map(folderSizes);
      chunk.forEach((p, i) => next.set(p, found[i] ?? 0));
      folderSizes = next;
    }
  }

  function startSearch() {
    consoleLine("File Search", `Starting file search in ${rootName ?? t("Startup Disk")}...`);
    run = Date.now();
    all = [];
    selected = new Set();
    // Folders are measured again: a new search showed the sizes of the one before.
    asked.clear();
    folderSizes = new Map();
    editingPath = null;
    unread = { count: 0, paths: [] };
    searching = true;
    hasSearched = true;
    startTime = Date.now();
    elapsed = 0;
    redraw(true);
    clearInterval(timer);
    timer = setInterval(() => {
      if (startTime !== null) elapsed = (Date.now() - startTime) / 1000;
    }, 100);
    api
      .startFileSearch(run, root, $state.snapshot(filters), {
        includeSubfolders,
        includeHiddenFiles,
        caseSensitive,
        searchType,
        excludeSystemFolders,
      })
      .catch((error: unknown) => {
        finish();
        void showFailure(error);
      });
  }

  function finish() {
    searching = false;
    clearInterval(timer);
    if (startTime !== null) elapsed = (Date.now() - startTime) / 1000;
    redraw(true);
  }

  function stopSearch() {
    consoleLine("File Search", "Stopping file search...");
    void api.stopFileSearch();
    finish();
    consoleLine("File Search", "✓ File search stopped");
  }

  function clear() {
    all = [];
    selected = new Set();
    hasSearched = false;
    startTime = null;
    elapsed = 0;
    removedRows = [];
    unread = { count: 0, paths: [] };
    filters = [];
    redraw(true);
  }

  function addFilter(filter: SearchFilter) {
    dialog = null;
    // Two filters alike are one (`FilterType.id`).
    if (!filters.some((f) => filterId(f) === filterId(filter))) filters = [...filters, filter];
  }

  function showFilterMenu() {
    if (!filterButton) return;
    const open = (kind: Exclude<FilterKind, "kind">) => () => (dialog = kind);
    void popupBelow(filterButton, [
      { text: t("Name"), action: open("name") },
      { text: t("Extension"), action: open("extension") },
      { text: t("Size"), action: open("size") },
      { text: t("Date"), action: open("date") },
      { text: t("Tags"), action: open("tags") },
      { text: t("Comment"), action: open("comment") },
      {
        text: t("Kind"),
        submenu: MODES.kind.map(([mode, title]) => ({ text: t(title), action: () => addFilter({ kind: "kind", mode }) })),
      },
    ]);
  }

  async function chooseFolder() {
    const path = await api.chooseSearchFolder(t("Choose"));
    if (path === null) return;
    root = path;
    rootName = path.split("/").filter((p) => p !== "").pop() ?? "/";
  }

  function showVolumes() {
    if (!volumeButton) return;
    const entries: MenuEntry[] = [
      {
        text: t("Startup Disk"),
        action: () => {
          root = "/";
          rootName = null;
        },
      },
    ];
    if (appState.volumes && appState.volumes.length > 0) {
      entries.push({ separator: true });
      for (const volume of appState.volumes) {
        entries.push({
          text: volume.name,
          action: () => {
            root = volume.path;
            rootName = volume.name;
          },
        });
      }
    }
    entries.push({ separator: true }, { text: t("Choose Folder..."), action: () => void chooseFolder() });
    void popupBelow(volumeButton, entries);
  }

  function showTypes() {
    if (!typeButton) return;
    void popupBelow(
      typeButton,
      SEARCH_TYPES.map((s) => ({
        text: t(s.title),
        action: () => {
          searchType = s.id;
          // As in Swift: Files Only searches one level.
          includeSubfolders = s.id !== "filesOnly";
        },
      })),
    );
  }

  function sort(column: SortColumn) {
    if (sortColumn === column) ascending = !ascending;
    else {
      sortColumn = column;
      ascending = true;
    }
  }

  async function renamed(row: SearchRow, name: string | null) {
    editingPath = null;
    if (name === null) return;
    try {
      const updated = await api.renameSearchItem<SearchRow>(row.path, name);
      // What a renamed folder holds follows it.
      const moved = new Set([row.path]);
      const renamedPath = (path: string) => (isInside(path, moved) ? updated.path + path.slice(row.path.length) : path);
      all = all.map((r) => (r.path === row.path ? updated : row.isDirectory ? { ...r, path: renamedPath(r.path) } : r));
      selected = new Set([...selected].map(renamedPath));
      redraw(true);
    } catch (error) {
      await api.showAlert("critical", t("Rename Failed"), t("Failed to rename '%@' to '%@'. Error: %@", row.name, name, String(error)), [t("Okay")]);
    }
  }

  async function remove(list: SearchRow[], failure: string, single: boolean) {
    if (list.length === 0 || !(await confirmedRemoval())) return;
    const one = list.length === 1 && single;
    consoleLine("File Search", one ? `Starting deletion of ${list[0]!.name}...` : `Starting deletion of ${list.length} selected file(s)...`);
    const result = await api.removeSearchItems(list.map((r) => r.path));
    void updateUndoItems();
    const gone = new Set(result.gone);
    // Only the items that left their place leave the list, with those a removed folder held.
    removedRows.push(...all.filter((r) => isInside(r.path, gone)));
    all = all.filter((r) => !isInside(r.path, gone));
    selected = new Set([...selected].filter((p) => !isInside(p, gone)));
    redraw(true);
    if (result.error || gone.size < list.length) await api.showAlert("critical", t("Deletion Failed"), failure, [t("Okay")]);
    else consoleLine("File Search", one ? `✓ Completed deletion of ${list[0]!.name}` : `✓ Completed deletion of ${list.length} file(s)`);
  }

  function deleteRow(row: SearchRow) {
    void remove([row], t("Failed to delete '%@'. The file may require additional permissions or may not exist.", row.name), true);
  }

  function deleteSelected() {
    void remove(ticked, t("Failed to delete some selected files. They may require additional permissions or may not exist."), false);
  }

  function toggleAll() {
    selected = allTicked ? new Set() : new Set(rows.map((r) => r.path));
  }

  const unlisten: UnlistenFn[] = [];
  onMount(async () => {
    if (appState.volumes === null) void loadVolumes().catch(() => {});
    unlisten.push(
      await listen<{ run: number; rows: SearchRow[] }>("file-search-found", (event) => {
        if (event.payload.run !== run) return;
        all.push(...event.payload.rows);
        redraw();
      }),
      await listen<{ run: number; count: number; stopped: boolean; unread: number; unreadPaths: string[] }>("file-search-done", (event) => {
        if (event.payload.run !== run) return;
        finish();
        // The search passed over them in silence, "No results" included.
        unread = { count: event.payload.unread, paths: event.payload.unreadPaths };
        if (!event.payload.stopped) consoleLine("File Search", `✓ File search completed - found ${event.payload.count} result(s)`);
      }),
    );
  });
  onDestroy(() => {
    clearInterval(timer);
    unlisten.forEach((u) => u());
    if (searching) void api.stopFileSearch();
  });

  // Tools › Refresh (`FileSearchViewShouldRefresh`): the same search again.
  const refreshAtMount = untrack(() => appState.refresh.fileSearch);
  $effect(() => {
    if (appState.refresh.fileSearch !== refreshAtMount && untrack(() => hasSearched)) untrack(() => startSearch());
  });

  // Undo Removal (`FileSearchViewShouldUndo`): the items back in their place return to the
  // list. (The Swift page brought back every item removed since the search, even those still
  // in the Trash.)
  const undoAtMount = untrack(() => appState.refresh.fileSearchUndo);
  $effect(() => {
    if (appState.refresh.fileSearchUndo === undoAtMount) return;
    untrack(() => {
      const candidates = removedRows;
      void api.existingPaths(candidates.map((r) => r.path)).then((back) => {
        const returned = new Set(back);
        const known = new Set(all.map((r) => r.path));
        all.push(...candidates.filter((r) => returned.has(r.path) && !known.has(r.path)));
        removedRows = removedRows.filter((r) => !returned.has(r.path));
        redraw(true);
      });
    });
  });
</script>

<div class="toolbar-group control-capsule">
  <ConsoleButton />
  <button bind:this={filterButton} class="with-title" onclick={showFilterMenu}>
    <Symbol name="line.3.horizontal.decrease.circle" size={14} />
    {t("Add Filter")}
  </button>
  <button disabled={count === 0} title={t("Clear")} aria-label={t("Clear")} onclick={clear}>
    <Symbol name="trash" size={14} />
  </button>
  {#if searching}
    <button title={t("Stop")} aria-label={t("Stop")} onclick={stopSearch}>
      <Symbol name="stop.fill" size={14} />
    </button>
  {:else}
    <button title={t("Search")} aria-label={t("Search")} onclick={startSearch}>
      <Symbol name="play.fill" size={14} />
    </button>
  {/if}
</div>

<div class="view">
  <div class="controls">
    <div class="options">
      <button bind:this={volumeButton} class="capsule accent" onclick={showVolumes}>
        <Symbol name="externaldrive" size={13} />
        <span>{rootName ?? t("Startup Disk")}</span>
        <Symbol name="chevron.down" size={9} />
      </button>
      <button bind:this={typeButton} class="capsule" onclick={showTypes}>
        <Symbol name={searchTypeOption.icon} size={13} />
        <span>{t(searchTypeOption.title)}</span>
        <Symbol name="chevron.down" size={9} />
      </button>
      <label class={{ disabled: searchType === "filesOnly" }}>
        <input type="checkbox" bind:checked={includeSubfolders} disabled={searchType === "filesOnly"} />
        {t("Include subfolders")}
      </label>
      <label><input type="checkbox" bind:checked={excludeSystemFolders} />{t("Exclude system folders")}</label>
      <label><input type="checkbox" bind:checked={includeHiddenFiles} />{t("Include hidden files")}</label>
      <label><input type="checkbox" bind:checked={caseSensitive} />{t("Case sensitive")}</label>
    </div>
    {#if filters.length > 0}
      <div class="chips">
        {#each filters as filter, index (filterId(filter))}
          <FilterChip
            {filter}
            onupdate={(updated) => (filters = filters.map((f, i) => (i === index ? updated : f)))}
            onremove={() => (filters = filters.filter((f) => filterId(f) !== filterId(filter)))}
          />
        {/each}
      </div>
    {/if}
  </div>

  {#if hasSearched || searching}
    <div class="stats">
      <span class="count monospaced-digits">
        {t("%lld results", count)}
        {#if unread.count > 0}
          <InfoButton
            text={t("These folders could not be read: what they hold is missing from the results.")}
            label={t("%lld folders could not be read", unread.count)}
            warning
          >
            {#snippet extra()}
              <div class="unread">
                {#each unread.paths as path (path)}<div>{path}</div>{/each}
                {#if unread.paths.length < unread.count}<div>…</div>{/if}
              </div>
              {#if appState.fullDiskAccess === false}
                <button class="access" onclick={() => void api.openFullDiskAccessSettings()}>{t("Open Full Disk Access Settings")}</button>
              {/if}
            {/snippet}
          </InfoButton>
        {/if}
      </span>
      <span class="spacer"></span>
      <button disabled={selectedRow === null} onclick={() => selectedRow && void api.openPath(selectedRow.path)}>
        <Symbol name="arrow.up.forward.app" size={11} />
        {t("Open")}
      </button>
      <button disabled={selectedRow === null} onclick={() => selectedRow && (editingPath = selectedRow.path)}>
        <Symbol name="pencil" size={11} />
        {t("Rename")}
      </button>
      <button class="delete" disabled={ticked.length === 0} onclick={deleteSelected}>
        <Symbol name="trash" size={11} />
        {ticked.length > 1 ? t("Delete %lld Selected", ticked.length) : t("Delete")}
      </button>
      <span class="spacer"></span>
      <span class="elapsed monospaced-digits">
        {#if startTime !== null}{t("Elapsed Time: %@", elapsedText(elapsed))}{/if}
      </span>
    </div>
  {/if}

  {#if count === 0 && !searching}
    <div class="empty">
      {#if hasSearched}
        <p class="title2">{t("No results")}</p>
        <p>{t("Try adjusting your filters")}</p>
      {:else}
        <p class="title2">{t("Ready to search")}</p>
        <p>{t("Add filters and click Play to find files")}</p>
      {/if}
    </div>
  {:else}
    <ResultsTable
      {rows}
      {selected}
      {sortColumn}
      {ascending}
      {editingPath}
      {folderSizes}
      {sizeText}
      scrollIndicators={scrollIndicators.value}
      onselect={(s) => (selected = s)}
      onsort={sort}
      onrename={(row) => (editingPath = row.path)}
      onrenamed={(row, name) => void renamed(row, name)}
      ondelete={deleteRow}
      ondeleteselected={deleteSelected}
      onmeasure={(paths) => void measure(paths)}
    />
  {/if}

  {#if count > 0 || searching}
    <div class="status">
      <button class="select-all" onclick={toggleAll}>
        {allTicked ? t("Deselect All") : t("Select All")}
      </button>
      {#if selectedRow}
        <span class="divider"></span>
        <PathBar path={selectedRow.path} />
      {:else}
        <span class="spacer"></span>
      {/if}
      {#if searching}
        <span class="spinner" role="progressbar" aria-label={t("Search")}></span>
      {/if}
      <div class="filter">
        <Symbol name="magnifyingglass" size={10} />
        <input bind:value={quickFilter} placeholder={t("Filter")} aria-label={t("Filter")} spellcheck="false" />
        {#if quickFilter !== ""}
          <button onclick={() => (quickFilter = "")} aria-label={t("Clear text")} title={t("Clear text")}>
            <Symbol name="xmark.circle.fill" size={10} />
          </button>
        {/if}
      </div>
    </div>
  {/if}
</div>

{#if dialog}
  <FilterSheet kind={dialog} onadd={addFilter} oncancel={() => (dialog = null)} />
{/if}

<style>
  .toolbar-group button {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    min-width: 30px;
    height: 28px;
    border-radius: 14px;
  }
  .toolbar-group button.with-title {
    padding: 0 10px;
  }
  .toolbar-group button:hover:not(:disabled) {
    background: color-mix(in srgb, var(--primary-text) 10%, transparent);
  }
  .toolbar-group button:disabled {
    opacity: 0.5;
  }
  .view {
    position: relative;
    height: 100%;
    display: flex;
    flex-direction: column;
    padding-top: 52px;
  }
  .controls {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 5px 20px 0;
  }
  /* One row when it fits; with the longer translations the options go to a second row. */
  .options {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 12px;
  }
  .capsule {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 5px 12px;
    border-radius: 999px;
    background: var(--secondary-bg);
  }
  .capsule.accent {
    color: var(--accent);
  }
  label {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: var(--font-subheadline);
  }
  label.disabled {
    opacity: 0.5;
  }
  .chips {
    display: flex;
    gap: 8px;
    overflow-x: auto;
    scrollbar-width: none;
  }
  .chips::-webkit-scrollbar {
    display: none;
  }
  .stats {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 16px 20px;
    font-size: var(--font-caption);
    color: var(--secondary-text);
  }
  .stats .count {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 2px;
    width: 200px;
  }
  /* The sign of the button lines up with the text above it. */
  .stats .count :global(.info) {
    padding: 0;
  }
  .stats .count :global(.info .label) {
    font-size: var(--font-caption);
  }
  .unread {
    display: flex;
    flex-direction: column;
    gap: 6px;
    align-self: stretch;
    max-height: 180px;
    overflow-y: auto;
    font-size: var(--font-caption);
    overflow-wrap: anywhere;
    -webkit-user-select: text;
    user-select: text;
  }
  .stats .access {
    color: var(--accent);
  }
  .stats .elapsed {
    width: 200px;
    text-align: right;
  }
  .stats button {
    display: flex;
    align-items: center;
    gap: 4px;
    color: var(--primary-text);
  }
  .stats button.delete {
    color: var(--red, #ff3b30);
  }
  .stats button:disabled {
    opacity: 0.4;
  }
  .spacer {
    flex: 1;
  }
  .empty {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 6px;
    color: var(--secondary-text);
  }
  .empty p {
    margin: 0;
  }
  .title2 {
    font-size: var(--font-title2);
  }
  .status {
    flex: none;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 12px;
    background: var(--primary-bg);
    font-size: var(--font-caption);
  }
  .select-all {
    flex: none;
    padding-left: 4px;
    color: var(--secondary-text);
  }
  .divider {
    flex: none;
    width: 1px;
    height: 12px;
    background: color-mix(in srgb, var(--primary-text) 20%, transparent);
  }
  .filter {
    flex: none;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 8px;
    border-radius: 6px;
    background: var(--secondary-bg);
    color: var(--secondary-text);
  }
  .filter input {
    width: 150px;
    border: none;
    outline: none;
    background: transparent;
    font-size: var(--font-caption);
    color: var(--primary-text);
    -webkit-user-select: text;
    user-select: text;
  }
  .filter button {
    display: flex;
    color: var(--secondary-text);
  }
  .spinner {
    flex: none;
    width: 12px;
    height: 12px;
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
</style>
