<!-- The Browse section (SearchInstallSection of Views/Brew/SearchInstallSection.swift): search,
     Installed (Outdated with Update All, Formulae with the "installed on request" filter,
     Casks; each with its order) or Available (Formulae, Casks), categories that fold, and the
     details of a package in a panel. Thousands of packages are offered: the list grows as it
     is scrolled. -->
<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import Symbol from "../lib/Symbol.svelte";
  import { api } from "../lib/api";
  import { language, t } from "../lib/i18n.svelte";
  import { popupBelow } from "../lib/menu";
  import { pref } from "../lib/prefs.svelte";
  import { appState } from "../state.svelte";
  import { brew, infoKey, loadAvailable, outdatedVersions, updateAll } from "./brewState.svelte";
  import {
    availableRow,
    CATEGORIES,
    installedRow,
    matches,
    SORTS,
    sortRows,
    type BrowseRow as Row,
    type Category,
    type SortId,
  } from "./browseList";
  import BrowseRow from "./BrowseRow.svelte";
  import DetailsDrawer from "./DetailsDrawer.svelte";

  const scrollIndicators = pref("settings.interface.scrollIndicators");
  const onlyOnRequest = pref("settings.brew.showOnlyInstalledOnRequest");
  const PAGE = 150;

  let tab = $state<"installed" | "available">("installed");
  let query = $state("");
  let collapsed = $state({ installed: new Set<Category>(), available: new Set<Category>() });
  let sorts = $state<{ formulae: SortId; casks: SortId }>({ formulae: "name", casks: "name" });
  let budget = $state(PAGE);
  let selected = $state<Row | null>(null);
  let sizeTexts = $state(new Map<number, string>());
  let sentinel: HTMLDivElement | undefined = $state();
  let scroller: HTMLDivElement | undefined = $state();

  // Swift waited half a second so the installed packages are read first.
  let timer: ReturnType<typeof setTimeout> | undefined;
  onMount(() => {
    timer = setTimeout(() => void loadAvailable(false), 500);
  });
  onDestroy(() => clearTimeout(timer));

  const availableNames = $derived(new Map((brew.available?.casks ?? []).map((p) => [p.name, p.displayName])));
  const appNames = $derived(new Map(appState.apps.map((a) => [a.path, a.name])));

  function appName(name: string): string | null {
    const path = brew.info[infoKey(name, true)]?.appPath;
    if (!path) return null;
    return appNames.get(path) ?? path.split("/").pop()?.replace(/\.app$/, "") ?? null;
  }

  function size(row: Row): number {
    return brew.info[infoKey(row.name, row.isCask)]?.size ?? 0;
  }

  const installedRows = $derived({
    formulae: brew.formulae.map((p) => installedRow(p, null, null)),
    casks: brew.casks.map((p) => installedRow(p, appName(p.name), availableNames.get(p.name) ?? null)),
  });

  type Group = { category: Category; rows: Row[]; loading: boolean; sort: SortId | null };

  const groups = $derived.by((): Group[] => {
    const lang = language();
    if (tab === "installed") {
      const all = [...installedRows.formulae, ...installedRows.casks];
      const outdated = all.filter((r) => outdatedVersions(r.name, r.isCask) !== undefined && matches(r, query, lang));
      const onRequest = new Set(brew.formulae.filter((p) => p.installedOnRequest).map((p) => p.name));
      const formulae = installedRows.formulae.filter((r) => matches(r, query, lang) && (!onlyOnRequest.value || onRequest.has(r.name)));
      const casks = installedRows.casks.filter((r) => matches(r, query, lang));
      const list: Group[] = [];
      if (outdated.length > 0) {
        list.push({ category: "outdated", rows: sortRows(outdated, sorts.formulae, size, lang), loading: brew.loadingOutdated, sort: sorts.formulae });
      }
      list.push({ category: "formulae", rows: sortRows(formulae, sorts.formulae, size, lang), loading: brew.loadingInstalled, sort: sorts.formulae });
      list.push({ category: "casks", rows: sortRows(casks, sorts.casks, size, lang), loading: brew.loadingInstalled, sort: sorts.casks });
      return list;
    }
    const formulae = (brew.available?.formulae ?? []).map((p) => availableRow(p, false)).filter((r) => matches(r, query, lang));
    const casks = (brew.available?.casks ?? []).map((p) => availableRow(p, true)).filter((r) => matches(r, query, lang));
    return [
      { category: "formulae", rows: formulae, loading: false, sort: null },
      { category: "casks", rows: casks, loading: false, sort: null },
    ].filter((g) => g.rows.length > 0) as Group[];
  });

  /** Headers and rows in order, the rows of folded categories left out. */
  const entries = $derived.by(() => {
    const list: ({ kind: "header"; group: Group; first: boolean } | { kind: "row"; row: Row; category: Category })[] = [];
    groups.forEach((group, index) => {
      list.push({ kind: "header", group, first: index === 0 });
      if (!collapsed[tab].has(group.category)) for (const row of group.rows) list.push({ kind: "row", row, category: group.category });
    });
    return list;
  });
  const shown = $derived(entries.slice(0, budget));

  const total = $derived(
    tab === "installed" ? brew.formulae.length + brew.casks.length : (brew.available?.formulae.length ?? 0) + (brew.available?.casks.length ?? 0),
  );
  const loading = $derived(tab === "installed" ? brew.loadingInstalled : brew.loadingAvailable);
  const noResults = $derived(query !== "" && groups.every((g) => g.rows.length === 0));

  // A new tab or search starts at the top with the first rows.
  $effect(() => {
    void tab;
    void query;
    budget = PAGE;
    scroller?.scrollTo({ top: 0 });
  });

  $effect(() => {
    if (!sentinel || !scroller) return;
    const observer = new IntersectionObserver(
      (seen) => {
        if (seen.some((s) => s.isIntersecting) && budget < entries.length) budget += PAGE;
      },
      { root: scroller, rootMargin: "600px" },
    );
    observer.observe(sentinel);
    return () => observer.disconnect();
  });

  $effect(() => {
    const wanted = [...new Set(Object.values(brew.info).map((i) => i.size))].filter((s) => !sizeTexts.has(s));
    if (wanted.length === 0) return;
    api
      .formatSizes(wanted)
      .then((texts) => {
        const next = new Map(sizeTexts);
        wanted.forEach((value, index) => next.set(value, texts[index] ?? ""));
        sizeTexts = next;
      })
      .catch(() => {});
  });

  function sizeText(row: Row): string | null {
    const info = brew.info[infoKey(row.name, row.isCask)] ?? brew.info[infoKey(row.name.split("/").pop() ?? row.name, row.isCask)];
    return info ? (sizeTexts.get(info.size) ?? null) : null;
  }

  function toggle(group: Group) {
    if (group.rows.length === 0 || group.loading) return;
    const next = new Set(collapsed[tab]);
    if (next.has(group.category)) next.delete(group.category);
    else next.add(group.category);
    collapsed = { ...collapsed, [tab]: next };
  }

  function showSorts(event: MouseEvent, group: Group) {
    event.stopPropagation();
    const key: "formulae" | "casks" = group.category === "casks" ? "casks" : "formulae";
    void popupBelow(
      event.currentTarget as Element,
      SORTS.map((s) => ({ text: t(s.title), action: () => (sorts = { ...sorts, [key]: s.id }) })),
    );
  }

  function sortOf(group: Group): (typeof SORTS)[number] {
    const id = group.category === "casks" ? sorts.casks : sorts.formulae;
    return SORTS.find((s) => s.id === id) ?? SORTS[0];
  }
</script>

<div class="browse">
  <div class="search-bar">
    <div class="search control-capsule">
      <span class="secondary"><Symbol name="magnifyingglass" size={13} /></span>
      <input bind:value={query} placeholder={t("Search...")} spellcheck="false" aria-label={t("Search...")} />
      {#if query !== ""}
        <button class="secondary" onclick={() => (query = "")} aria-label={t("Clear text")} title={t("Clear text")}>
          <Symbol name="xmark.circle.fill" size={13} />
        </button>
      {/if}
    </div>
    <div class="segmented" role="tablist">
      {#each [["installed", "Installed"], ["available", "Available"]] as const as [id, title] (id)}
        <button
          role="tab"
          aria-selected={tab === id}
          class={{ selected: tab === id }}
          onclick={() => {
            if (tab !== id) query = "";
            tab = id;
          }}>{t(title)}</button
        >
      {/each}
    </div>
  </div>

  <div class="counts caption">
    <span class="monospaced-digits">{t("%lld packages", total)}</span>
    {#if tab === "installed" && (brew.outdated?.length ?? 0) > 0}
      <span>|</span>
      <span class="monospaced-digits">{t("%lld outdated", brew.outdated?.length ?? 0)}</span>
    {/if}
    {#if loading}<span>{t("Loading...")}</span>{/if}
  </div>

  {#if noResults}
    <div class="empty">
      <Symbol name="exclamationmark.magnifyingglass" size={50} />
      <p class="title2">{t("No results found")}</p>
      <p class="caption">{t("Try a different search term")}</p>
    </div>
  {:else if tab === "available" && brew.availableError !== "" && !brew.available}
    <div class="empty">
      <Symbol name="exclamationmark.triangle" size={40} />
      <p class="caption selectable">{brew.availableError}</p>
    </div>
  {:else}
    <div class={["scroll", { "no-indicators": !scrollIndicators.value }]} bind:this={scroller}>
      {#each shown as entry (entry.kind === "header" ? `h:${entry.group.category}` : `r:${entry.category}:${entry.row.name}`)}
        {#if entry.kind === "header"}
          {const group = $derived(entry.group)}
          {const info = $derived(CATEGORIES[group.category])}
          <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions (the chevron button folds it from the keyboard) -->
          <div class={["header", { first: entry.first }]} onclick={() => toggle(group)}>
            <button
              class={["chevron", { hidden: group.rows.length === 0 }]}
              aria-label={t(info.title)}
              aria-expanded={!collapsed[tab].has(group.category)}
              onclick={(event) => {
                event.stopPropagation();
                toggle(group);
              }}
            >
              <Symbol name={collapsed[tab].has(group.category) ? "chevron.right" : "chevron.down"} size={10} />
            </button>
            <span class="accent"><Symbol name={info.icon} size={14} /></span>
            <span class="headline">{t(info.title)}</span>
            {#if group.loading}
              <span class="spinner" role="progressbar"></span>
            {:else}
              <span class="caption">({group.rows.length})</span>
            {/if}
            {#if tab === "installed" && group.category === "formulae"}
              <button
                class={onlyOnRequest.value ? "green" : "secondary"}
                title={t("Show only formulae installed on request (not as dependencies)")}
                aria-label={t("Show only formulae installed on request (not as dependencies)")}
                aria-pressed={!!onlyOnRequest.value}
                onclick={(event) => {
                  event.stopPropagation();
                  onlyOnRequest.value = !onlyOnRequest.value;
                }}
              >
                <Symbol name={onlyOnRequest.value ? "leaf.fill" : "leaf"} size={13} />
              </button>
            {/if}
            <span class="spacer"></span>
            {#if group.sort !== null}
              {const option = $derived(sortOf(group))}
              <button class="sort caption" title={t("Sort by %@", t(option.title))} onclick={(event) => showSorts(event, group)}>
                <Symbol name={option.icon} size={10} />
                {t(option.title)}
              </button>
            {/if}
            {#if group.category === "outdated" && group.rows.length > 1}
              <button
                class="caption accent"
                onclick={(event) => {
                  event.stopPropagation();
                  void updateAll(group.rows.map((r) => ({ name: r.name, isCask: r.isCask })));
                }}>{t("Update All")}</button
              >
            {/if}
          </div>
        {:else}
          <BrowseRow row={entry.row} sizeText={sizeText(entry.row)} oninfo={() => (selected = entry.row)} />
        {/if}
      {/each}
      <div class="sentinel" bind:this={sentinel}></div>
    </div>
  {/if}
</div>

{#if selected}
  {const row = $derived(selected)}
  <DetailsDrawer {row} onclose={() => (selected = null)} />
{/if}

<style>
  .browse {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .search-bar {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 20px 0;
  }
  .search {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 8px;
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
  .secondary,
  .green,
  .accent {
    display: flex;
  }
  .green {
    color: var(--green);
  }
  .accent {
    color: var(--accent);
  }
  .segmented {
    display: flex;
    padding: 2px;
    gap: 2px;
    border-radius: 7px;
    background: color-mix(in srgb, var(--primary-text) 8%, transparent);
  }
  .segmented button {
    padding: 3px 12px;
    border-radius: 5px;
  }
  .segmented button.selected {
    background: var(--primary-bg);
    box-shadow: 0 1px 2px rgb(0 0 0 / 0.2);
  }
  .counts {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 20px;
  }
  .caption {
    margin: 0;
    font-size: var(--font-caption);
    color: var(--secondary-text);
  }
  .selectable {
    -webkit-user-select: text;
    user-select: text;
    text-align: center;
    max-width: 500px;
  }
  .empty {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    color: var(--secondary-text);
  }
  .title2 {
    margin: 0;
    font-size: var(--font-title2);
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 10px 20px 20px;
  }
  .scroll.no-indicators {
    scrollbar-width: none;
  }
  .scroll.no-indicators::-webkit-scrollbar {
    display: none;
  }
  .header {
    flex: none;
    display: flex;
    align-items: center;
    gap: 8px;
    padding-top: 20px;
  }
  .header.first {
    padding-top: 0;
  }
  .chevron {
    display: flex;
    width: 10px;
    color: var(--secondary-text);
  }
  .chevron.hidden {
    visibility: hidden;
  }
  .headline {
    font-weight: 600;
  }
  .spacer {
    flex: 1;
  }
  .sort {
    display: flex;
    align-items: center;
    gap: 4px;
    color: var(--primary-text);
  }
  .spinner {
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
  .sentinel {
    flex: none;
    height: 1px;
  }
</style>
