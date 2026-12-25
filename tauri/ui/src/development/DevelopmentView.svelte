<!-- The Developer page (port of EnvironmentCleanerView of Views/DevelopmentView.swift): the
     folders where development tools keep their caches, chosen by tool in the toolbar menu
     ("All" shows them by tool in boxes that fold), with search, sizes, Delete Folder / Delete
     Contents per row or for the selection, and for VS Code and Cursor the workspace storage
     cleaner, for Pip the pip packages. -->
<script lang="ts">
  import { consoleLine } from "../lib/console.svelte";
  import ConsoleButton from "../lib/ConsoleButton.svelte";
  import { onDestroy, onMount, untrack } from "svelte";
  import Symbol from "../lib/Symbol.svelte";
  import { api, type DevEnvironment } from "../lib/api";
  import { showFailure } from "../lib/failure";
  import { language, t } from "../lib/i18n.svelte";
  import { popupBelow } from "../lib/menu";
  import { pref } from "../lib/prefs.svelte";
  import { confirmedRemoval, showRemovalFailure } from "../lib/removal";
  import { appState } from "../state.svelte";
  import { updateUndoItems } from "../appMenu";
  import { relativeTime } from "../files/fileList";
  import PathRow from "./PathRow.svelte";
  import WorkspaceCleaner from "./WorkspaceCleaner.svelte";
  import PipCleaner from "./PipCleaner.svelte";
  import { contains } from "./devList";

  const scrollIndicators = pref("settings.interface.scrollIndicators");
  const WORKSPACE_IDES = ["VS Code", "Cursor"];

  let environments = $state<DevEnvironment[]>([]);
  let loading = $state(false);
  let lastRefresh = $state<number | null>(null);
  let now = $state(Date.now());
  let search = $state("");
  let selected = $state(new Set<string>());
  let collapsed = $state(new Set<string>());
  let busy = $state(false);
  let sizes = $state(new Map<string, number>());
  let sizeTexts = $state(new Map<number, string>());
  let menuButton: HTMLButtonElement | undefined = $state();
  let run = 0;

  const allPaths = $derived(environments.flatMap((e) => e.paths));
  const chosen = $derived(appState.selectedEnvironment);
  const chosenLabel = $derived(chosen === null ? t("Select Environment") : chosen === "All" ? t("All") : chosen);
  /** The tools shown, with the paths the search keeps. */
  const shown = $derived.by(() => {
    if (chosen === null) return [];
    const list = chosen === "All" ? environments.filter((e) => e.paths.length > 0) : environments.filter((e) => e.name === chosen);
    return list
      .map((e) => ({ name: e.name, paths: search === "" ? e.paths : e.paths.filter((p) => contains(p.path, search, language())) }))
      .filter((e) => chosen !== "All" || e.paths.length > 0);
  });
  const shownPaths = $derived(shown.flatMap((e) => e.paths.map((p) => p.path)));
  const allSelected = $derived(shownPaths.length > 0 && shownPaths.every((p) => selected.has(p)));

  $effect(() => {
    const wanted = [...new Set(sizes.values())].filter((s) => !sizeTexts.has(s));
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

  async function measure(paths: string[], current: number) {
    for (let index = 0; index < paths.length; index += 10) {
      const chunk = paths.slice(index, index + 10);
      const found = await api.itemSizes(chunk).catch(() => null);
      if (current !== run || !found) return;
      const next = new Map(sizes);
      chunk.forEach((path, i) => next.set(path, found[i] ?? 0));
      sizes = next;
    }
  }

  async function refresh() {
    const current = ++run;
    consoleLine("Developer", "Refreshing development paths...");
    loading = true;
    try {
      const list = await api.devEnvironments();
      if (current !== run) return;
      environments = list;
      lastRefresh = Date.now();
      consoleLine("Developer", "✓ Refreshed development paths");
      selected = new Set();
      sizes = new Map();
      const total = list.reduce((n, e) => n + e.paths.length, 0);
      // The tool chosen keeps its place while it has folders; "All" by default.
      const name = appState.selectedEnvironment;
      if (name !== null && name !== "All" && !list.some((e) => e.name === name && e.paths.length > 0)) appState.selectedEnvironment = null;
      if (name === "All" && total === 0) appState.selectedEnvironment = null;
      if (appState.selectedEnvironment === null && total > 0 && name === null) appState.selectedEnvironment = "All";
      void measure(
        list.flatMap((e) => e.paths.map((p) => p.path)),
        current,
      );
    } catch (error) {
      await showFailure(error);
    } finally {
      if (current === run) loading = false;
    }
  }

  let timer: ReturnType<typeof setInterval> | undefined;
  onMount(() => {
    timer = setInterval(() => (now = Date.now()), 1000);
    void refresh();
  });
  onDestroy(() => clearInterval(timer));

  // Tools › Refresh (`DevelopmentViewShouldRefresh`), or folders put back by Undo Removal.
  const refreshAtMount = untrack(() => appState.refresh.development);
  $effect(() => {
    if (appState.refresh.development !== refreshAtMount) untrack(() => void refresh());
  });

  function showEnvironments(event: MouseEvent) {
    event.stopPropagation();
    if (!menuButton) return;
    const entries = [{ name: "All", label: t("All"), count: allPaths.length }, ...environments.map((e) => ({ name: e.name, label: e.name, count: e.paths.length }))];
    void popupBelow(
      menuButton,
      entries.map((e) => ({
        text: `${e.label} (${e.count})`,
        enabled: e.count > 0,
        action: () => {
          appState.selectedEnvironment = e.name;
          selected = new Set();
        },
      })),
    );
  }

  function toggle(path: string) {
    const next = new Set(selected);
    if (next.has(path)) next.delete(path);
    else next.add(path);
    selected = next;
  }

  function toggleCollapsed(name: string) {
    const next = new Set(collapsed);
    if (next.has(name)) next.delete(name);
    else next.add(name);
    collapsed = next;
  }

  async function remove(paths: string[], contents: boolean) {
    busy = true;
    consoleLine(
      "Developer",
      contents ? `Starting deletion of contents from ${paths.length} folder(s)...` : `Starting deletion of ${paths.length} development folder(s)...`,
    );
    let failed = false;
    try {
      const result = await api.removeDevPaths(paths, contents);
      void updateUndoItems();
      failed = result.error !== null;
      if (!failed) consoleLine("Developer", contents ? "✓ Completed deletion of contents" : `✓ Completed deletion of ${paths.length} folder(s)`);
    } catch (error) {
      console.error(error);
      failed = true;
    } finally {
      busy = false;
      await refresh();
    }
    if (failed) await showRemovalFailure(paths.map((p) => p.split("/").pop() ?? p));
  }

  /** Delete Folder or Delete Contents of a row. */
  async function removeOne(path: string, contents: boolean) {
    if (await confirmedRemoval()) await remove([path], contents);
  }

  async function deleteSelected(contents: boolean) {
    const count = selected.size;
    const message = contents
      ? t("This will delete the contents of %lld selected folders. Are you sure?", count)
      : t("This will delete %lld selected folders. Are you sure?", count);
    const answer = await api.showAlert("warning", t("Warning"), message, [t("Okay"), t("Cancel")]);
    if (answer === 0) await remove([...selected], contents);
  }
</script>

<div class="toolbar-group control-capsule">
  <ConsoleButton />
  <button bind:this={menuButton} class="with-title" onclick={showEnvironments}>
    <Symbol name="list.bullet" size={13} />
    {chosenLabel}
  </button>
  <button disabled={loading} title={t("Refresh")} aria-label={t("Refresh")} onclick={() => void refresh()}>
    <Symbol name="arrow.counterclockwise" size={14} />
  </button>
</div>

<div class="view">
  <div class="search control-capsule">
    <span class="secondary"><Symbol name="magnifyingglass" size={13} /></span>
    <input bind:value={search} placeholder={t("Search...")} spellcheck="false" aria-label={t("Search...")} />
    {#if search !== ""}
      <button class="secondary" onclick={() => (search = "")} aria-label={t("Clear text")} title={t("Clear text")}>
        <Symbol name="xmark.circle.fill" size={13} />
      </button>
    {/if}
  </div>

  {#if chosen !== null && (chosen !== "All" || shown.length > 0 || search !== "")}
    <div class="stats">
      <span class="monospaced-digits">{t("%lld paths", shownPaths.length)}</span>
      {#if loading}<span>{t("Loading...")}</span>{/if}
      <span class="spacer"></span>
      {#if lastRefresh !== null}
        <span class="monospaced-digits">{t("Updated %@", relativeTime(lastRefresh, now, language()))}</span>
      {/if}
    </div>

    <div class={["scroll", { "no-indicators": !scrollIndicators.value }]}>
      {#if WORKSPACE_IDES.includes(chosen)}
        {#key chosen}
          <WorkspaceCleaner ide={chosen} scrollIndicators={!!scrollIndicators.value} />
        {/key}
      {:else if chosen === "Pip"}
        <PipCleaner scrollIndicators={!!scrollIndicators.value} />
      {/if}

      {#if chosen === "All"}
        {#each shown as environment (environment.name)}
          <section class="group">
            <button class="group-header" onclick={() => toggleCollapsed(environment.name)} aria-expanded={!collapsed.has(environment.name)}>
              <span class="chevron"><Symbol name={collapsed.has(environment.name) ? "chevron.right" : "chevron.down"} size={10} /></span>
              <span class="group-title">{environment.name}</span>
              <span class="group-count">({environment.paths.length})</span>
            </button>
            {#if !collapsed.has(environment.name)}
              <div class="rows">
                {#each environment.paths as item (item.path)}
                  <PathRow
                    path={item.path}
                    isFolder={item.isFolder}
                    kind={item.kind}
                    selected={selected.has(item.path)}
                    sizeText={sizeTexts.get(sizes.get(item.path) ?? -1) ?? ""}
                    {busy}
                    ontoggle={() => toggle(item.path)}
                    ondelete={(contents) => void removeOne(item.path, contents)}
                  />
                {/each}
              </div>
            {/if}
          </section>
        {/each}
      {:else}
        <div class="rows">
          {#each shown[0]?.paths ?? [] as item (item.path)}
            <PathRow
              path={item.path}
              isFolder={item.isFolder}
              kind={item.kind}
              selected={selected.has(item.path)}
              sizeText={sizeTexts.get(sizes.get(item.path) ?? -1) ?? ""}
              {busy}
              ontoggle={() => toggle(item.path)}
              ondelete={(contents) => void removeOne(item.path, contents)}
            />
          {/each}
        </div>
      {/if}
      <div class="bottom-space"></div>
    </div>
  {:else}
    <div class="empty">
      <p>{t("Select an environment to view stored cache")}</p>
    </div>
  {/if}

  {#if selected.size > 0}
    <div class="actions control-capsule">
      <button class="accent" onclick={() => (selected = allSelected ? new Set() : new Set(shownPaths))}>
        {allSelected ? t("Deselect All") : t("Select All")}
      </button>
      <span class="separator"></span>
      <button class="accent" disabled={busy} onclick={() => void deleteSelected(false)}>{t("Delete %lld Selected Folders", selected.size)}</button>
      <span class="separator"></span>
      <button class="accent" disabled={busy} onclick={() => void deleteSelected(true)}>{t("Delete %lld Selected Contents", selected.size)}</button>
    </div>
  {/if}
</div>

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
    padding: 52px 20px 0;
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
  .empty {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--secondary-text);
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .scroll.no-indicators {
    scrollbar-width: none;
  }
  .scroll.no-indicators::-webkit-scrollbar {
    display: none;
  }
  .group {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .group-header {
    display: flex;
    align-items: center;
    gap: 8px;
    text-align: left;
  }
  .chevron {
    display: flex;
    justify-content: center;
    width: 10px;
    color: var(--secondary-text);
  }
  .group-title {
    font-weight: 600;
  }
  .group-count {
    font-size: var(--font-caption);
    color: var(--secondary-text);
  }
  .rows {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .bottom-space {
    height: 70px;
    flex: none;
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
    white-space: nowrap;
  }
  .actions button {
    padding: 2px 4px;
  }
  .accent {
    color: var(--accent);
  }
  button:disabled {
    opacity: 0.5;
  }
  .separator {
    width: 1px;
    height: 10px;
    background: color-mix(in srgb, var(--primary-text) 20%, transparent);
  }
</style>
