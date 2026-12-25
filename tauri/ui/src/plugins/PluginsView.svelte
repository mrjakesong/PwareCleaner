<!-- The Plugins page (port of Views/PluginsView.swift): the plug-ins of the folders of each
     category (audio, preference panes, QuickLook, fonts…), by category in boxes that fold,
     with search, sort menu, sizes, selection and removal to the Trash. -->
<script lang="ts">
  import { consoleLine } from "../lib/console.svelte";
  import ConsoleButton from "../lib/ConsoleButton.svelte";
  import { onDestroy, onMount, untrack } from "svelte";
  import Symbol from "../lib/Symbol.svelte";
  import { api, type PluginRow as Plugin } from "../lib/api";
  import { language, t } from "../lib/i18n.svelte";
  import { popupBelow } from "../lib/menu";
  import { showFailure } from "../lib/failure";
  import { pref } from "../lib/prefs.svelte";
  import { confirmedRemoval } from "../lib/removal";
  import { appState } from "../state.svelte";
  import { updateUndoItems } from "../appMenu";
  import { relativeTime } from "../files/fileList";
  import PluginRow from "./PluginRow.svelte";
  import { CATEGORY_ICONS, SORTS, type SortId, filterPlugins, groupPlugins } from "./pluginList";

  const scrollIndicators = pref("settings.interface.scrollIndicators");

  let plugins = $state<Plugin[]>([]);
  let loading = $state(false);
  let lastRefresh = $state<number | null>(null);
  let now = $state(Date.now());
  let search = $state("");
  let sort = $state<SortId>("name");
  let selected = $state(new Set<string>());
  /** The related files ticked in the row of each plug-in, by its path. */
  let related = $state.raw(new Map<string, string[]>());
  let collapsed = $state(new Set<string>());
  let sizes = $state(new Map<string, number>());
  let sizeTexts = $state(new Map<number, string>());
  let sortButton: HTMLButtonElement | undefined = $state();
  /** The listing running; sizes of an earlier one are ignored. */
  let run = 0;

  const sortOption = $derived(SORTS.find((s) => s.id === sort) ?? SORTS[0]);
  const visible = $derived(filterPlugins(plugins, search, sort, sizes, language()));
  const groups = $derived(groupPlugins(visible));
  const allSelected = $derived(visible.length > 0 && visible.every((p) => selected.has(p.path)));
  /** The related files that go with the plug-ins ticked. */
  const selectedRelated = $derived([...new Set([...selected].flatMap((path) => related.get(path) ?? []))].filter((f) => !selected.has(f)));

  // The texts of the sizes known (ByteCountFormatter, on the Rust side).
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
  const sizeText = (size: number | undefined) => (size === undefined ? "" : (sizeTexts.get(size) ?? ""));

  /** Sizes are measured after the list is shown, twenty at a time. */
  async function measure(list: Plugin[], current: number) {
    for (let index = 0; index < list.length; index += 20) {
      const chunk = list.slice(index, index + 20).map((p) => p.path);
      const found = await api.itemSizes(chunk).catch(() => null);
      if (current !== run || !found) return;
      const next = new Map(sizes);
      chunk.forEach((path, i) => next.set(path, found[i] ?? 0));
      sizes = next;
    }
  }

  async function refresh() {
    const current = ++run;
    consoleLine("Plugins", "Refreshing plugins...");
    loading = true;
    plugins = [];
    selected = new Set();
    sizes = new Map();
    try {
      const list = await api.listPlugins();
      if (current !== run) return;
      plugins = list;
      lastRefresh = Date.now();
      consoleLine("Plugins", `✓ Loaded ${list.length} plugins`);
      void measure(list, current);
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

  // Tools › Refresh (`PluginsViewShouldRefresh`), or plug-ins put back by Undo Removal.
  const refreshAtMount = untrack(() => appState.refresh.plugins);
  $effect(() => {
    if (appState.refresh.plugins !== refreshAtMount) untrack(() => void refresh());
  });

  function showSorts(event: MouseEvent) {
    event.stopPropagation();
    if (!sortButton) return;
    void popupBelow(
      sortButton,
      SORTS.map((s) => ({ text: t(s.title), action: () => (sort = s.id) })),
    );
  }

  function toggle(path: string) {
    const next = new Set(selected);
    if (next.has(path)) next.delete(path);
    else next.add(path);
    selected = next;
  }

  function toggleCollapsed(category: string) {
    const next = new Set(collapsed);
    if (next.has(category)) next.delete(category);
    else next.add(category);
    collapsed = next;
  }

  /** Only the plug-ins that left their place leave the list (the Swift page took them all off
   * when a removal failed halfway). */
  function drop(gone: string[]) {
    const out = new Set(gone);
    plugins = plugins.filter((p) => !out.has(p.path));
    selected = new Set([...selected].filter((p) => !out.has(p)));
  }

  function setRelated(plugin: string, files: string[]) {
    if (files.length === 0 && !related.has(plugin)) return;
    const next = new Map(related);
    if (files.length > 0) next.set(plugin, files);
    else next.delete(plugin);
    related = next;
  }

  async function remove(list: Plugin[], files: string[], failure: string, one: boolean) {
    if (!(await confirmedRemoval())) return;
    consoleLine("Plugins", one ? `Starting deletion of ${list[0]!.name}...` : `Starting deletion of ${list.length} selected plugin(s)...`);
    const result = await api.removePluginFiles(
      list.map((p) => ({ path: p.path, category: p.category, name: p.name })),
      files,
    );
    void updateUndoItems();
    drop(result.gone);
    if (!result.error) consoleLine("Plugins", one ? `✓ Completed deletion of ${list[0]!.name}` : `✓ Completed deletion of ${list.length} plugin(s)`);
    if (result.error) {
      // The rows left show their related files again only once searched.
      if (files.length > 0) void refresh();
      await api.showAlert("critical", t("Deletion Failed"), failure, [t("Okay")]);
    }
  }

  function removeOne(plugin: Plugin) {
    void remove([plugin], [], t("Failed to delete plugin '%@'. The plugin may require additional permissions or may not exist.", plugin.name), true);
  }

  function deleteSelected() {
    const list = plugins.filter((p) => selected.has(p.path));
    void remove(list, selectedRelated, t("Failed to delete some selected plugins. They may require additional permissions or may not exist."), false);
  }
</script>

<div class="toolbar-group control-capsule">
  <ConsoleButton />
  <button bind:this={sortButton} class="with-title" onclick={showSorts}>
    <Symbol name={sortOption.icon} size={13} />
    {t(sortOption.title)}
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

  {#if loading && plugins.length === 0}
    <div class="empty">
      <span class="spinner" role="progressbar" aria-label={t("Loading plugins...")}></span>
      <p class="title2">{t("Loading plugins...")}</p>
    </div>
  {:else if plugins.length === 0}
    <div class="empty">
      <p class="title2">{t("No plugins found")}</p>
    </div>
  {:else}
    <div class="stats">
      <span class="monospaced-digits">{t("%lld plugins", visible.length)}</span>
      {#if loading}<span>{t("Loading...")}</span>{/if}
      <span class="spacer"></span>
      {#if lastRefresh !== null}
        <span class="monospaced-digits">{t("Updated %@", relativeTime(lastRefresh, now, language()))}</span>
      {/if}
    </div>

    <div class={["scroll", { "no-indicators": !scrollIndicators.value }]}>
      {#each groups as [category, list] (category)}
        <section class="group">
          <button class="group-header" onclick={() => toggleCollapsed(category)} aria-expanded={!collapsed.has(category)}>
            <span class="chevron"><Symbol name={collapsed.has(category) ? "chevron.right" : "chevron.down"} size={10} /></span>
            {#if CATEGORY_ICONS[category]}
              <span class="group-icon"><Symbol name={CATEGORY_ICONS[category]} size={14} /></span>
            {/if}
            <span class="group-title">{category}</span>
            <span class="group-count">({list.length})</span>
          </button>
          {#if !collapsed.has(category)}
            <div class="rows" role="list">
              {#each list as plugin (plugin.path)}
                <PluginRow
                  {plugin}
                  selected={selected.has(plugin.path)}
                  sizeText={sizeText(sizes.get(plugin.path))}
                  formatSize={(size) => sizeText(size)}
                  ontoggle={() => toggle(plugin.path)}
                  onrelated={(files) => setRelated(plugin.path, files)}
                  onremove={() => removeOne(plugin)}
                  onremoved={() => {
                    void updateUndoItems();
                    void refresh();
                  }}
                />
              {/each}
            </div>
          {/if}
        </section>
      {/each}
      <div class="bottom-space"></div>
    </div>
  {/if}

  {#if selected.size > 0}
    <div class="actions control-capsule">
      <button class="accent" onclick={() => (selected = allSelected ? new Set() : new Set(visible.map((p) => p.path)))}>
        {allSelected ? t("Deselect All") : t("Select All")}
      </button>
      <span class="separator"></span>
      <button class="accent" onclick={deleteSelected}>{t("Delete %lld Selected", selected.size + selectedRelated.length)}</button>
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
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 10px;
    color: var(--secondary-text);
  }
  .empty p {
    margin: 0;
  }
  .title2 {
    font-size: var(--font-title2);
  }
  .spinner {
    width: 24px;
    height: 24px;
    border-radius: 50%;
    border: 3px solid color-mix(in srgb, var(--primary-text) 15%, transparent);
    border-top-color: var(--secondary-text);
    animation: spin 0.9s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .scroll.no-indicators {
    scrollbar-width: none;
  }
  .scroll.no-indicators::-webkit-scrollbar {
    display: none;
  }
  /* GroupBox with the collapsible style of Style/Styles.swift (no box drawn). */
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
  .group-icon {
    display: flex;
    justify-content: center;
    width: 20px;
    color: var(--accent);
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
    gap: 8px;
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
    /* Placed at left: 50%, the bar is laid out in the half that remains: without this its
       texts wrap long before it reaches the edges of the page. */
    white-space: nowrap;
  }
  .actions button {
    padding: 2px 4px;
  }
  .accent {
    color: var(--accent);
  }
  .separator {
    width: 1px;
    height: 10px;
    background: color-mix(in srgb, var(--primary-text) 20%, transparent);
  }
</style>
