<!-- The Lipo page (port of Views/LipoView/LipoView.swift): the apps and what removing the
     architectures this Mac does not use would save, sort menu, search, selection with Exclude
     and Start Lipo, the Info sidebar, and the "Important" note shown until closed once. -->
<script lang="ts">
  import { closeConsole, consoleLine } from "../lib/console.svelte";
  import ConsoleButton from "../lib/ConsoleButton.svelte";
  import { onDestroy, onMount, untrack } from "svelte";
  import Symbol from "../lib/Symbol.svelte";
  import StandardSheet from "../lib/StandardSheet.svelte";
  import { api } from "../lib/api";
  import { language, t } from "../lib/i18n.svelte";
  import { popupBelow } from "../lib/menu";
  import { showFailure } from "../lib/failure";
  import { getPref, jsonFromBytes, pref } from "../lib/prefs.svelte";
  import { appState, loadApps } from "../state.svelte";
  import { updateUndoItems } from "../appMenu";
  import { relativeTime } from "../files/fileList";
  import LipoRow from "./LipoRow.svelte";
  import LipoSidebar from "./LipoSidebar.svelte";
  import { SORTS, type Estimate, type SortId, visibleApps } from "./lipoList";

  const scrollIndicators = pref("settings.interface.scrollIndicators");
  const prune = pref("settings.lipo.pruneTranslations");
  const minSavings = pref("settings.lipo.filterMinSavings");
  const showZero = pref("settings.lipo.showZeroPercentSavings");
  const warning = pref("settings.lipo.warning");

  let search = $state("");
  let sort = $state<SortId>("name");
  let selected = $state(new Set<string>());
  let estimates = $state(new Map<string, Estimate>());
  let sizeTexts = $state(new Map<number, string>());
  let processing = $state(false);
  let refreshing = $state(false);
  let infoSidebar = $state(false);
  let totalSaved = $state(0);
  let lastRefresh = $state<number | null>(null);
  let now = $state(Date.now());
  let sortButton: HTMLButtonElement | undefined = $state();
  let run = 0;

  const excluded = $derived(new Set(jsonFromBytes<string[]>(getPref("settings.lipo.excludedApps"), [])));
  const visible = $derived(
    visibleApps(appState.apps, {
      excluded,
      search,
      estimates,
      showZero: showZero.value,
      minSavings: minSavings.value,
      sort,
      language: language(),
    }),
  );
  const sortOption = $derived(SORTS.find((s) => s.id === sort) ?? SORTS[0]);
  /** The apps ticked among those shown: Exclude and Start Lipo act on them alone. */
  const ticked = $derived(visible.filter((a) => selected.has(a.path)));
  const allSelected = $derived(visible.length > 0 && ticked.length === visible.length);
  const approximate = $derived([...estimates.values()].reduce((sum, e) => sum + e.savings, 0));

  $effect(() => {
    const wanted = [...new Set([...[...estimates.values()].map((e) => e.savings), totalSaved, approximate])].filter((s) => !sizeTexts.has(s));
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

  /** The estimates, a few apps at a time (the Swift page measured each row as it appeared). */
  async function measure(paths: string[]) {
    const current = run;
    for (let index = 0; index < paths.length; index += 3) {
      const chunk = paths.slice(index, index + 3);
      const found = await api.lipoSavings(chunk).catch(() => null);
      if (current !== run || !found) return;
      const next = new Map(estimates);
      chunk.forEach((path, i) => next.set(path, found[i] ?? { size: 0, savings: 0 }));
      estimates = next;
    }
  }

  async function refresh() {
    run++;
    consoleLine("Lipo", "Refreshing app list...");
    refreshing = true;
    estimates = new Map();
    selected = new Set();
    try {
      if (!appState.appsLoaded) await loadApps();
      lastRefresh = Date.now();
      consoleLine("Lipo", "✓ Refreshed app list");
      void measure(appState.apps.filter((a) => !excluded.has(a.path)).map((a) => a.path));
    } finally {
      refreshing = false;
    }
  }

  let timer: ReturnType<typeof setInterval> | undefined;
  onMount(() => {
    timer = setInterval(() => (now = Date.now()), 1000);
    void refresh();
  });
  onDestroy(() => {
    clearInterval(timer);
    run++;
  });

  // Tools › Refresh (`LipoViewShouldRefresh`), or translations put back by Undo Removal.
  const refreshAtMount = untrack(() => appState.refresh.lipo);
  $effect(() => {
    if (appState.refresh.lipo !== refreshAtMount) untrack(() => void refresh());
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

  function setExcluded(paths: Set<string>) {
    void api.prefsSetJsonData("settings.lipo.excludedApps", [...paths].sort());
  }

  function excludeSelected() {
    setExcluded(new Set([...excluded, ...ticked.map((a) => a.path)]));
    selected = new Set();
  }

  function unexclude(path: string) {
    const next = new Set(excluded);
    next.delete(path);
    setExcluded(next);
    if (!estimates.has(path)) void measure([path]);
  }

  async function startLipo() {
    const apps = ticked;
    if (apps.length === 0) return;
    // Thinning cannot be undone: asked first with Confirmation alerts on, as for one app.
    if (getPref("settings.general.confirmAlert")) {
      const arm = await api.machineIsArm().catch(() => true);
      const names = apps.map((a) => a.name).join(", ");
      const answer = await api.showAlert(
        "informational",
        t("App Lipo"),
        t("PwareCleaner will strip the %@ architecture from %@'s executable file to save space. Would you like to proceed?", arm ? "intel" : "arm64", names),
        [t("Okay"), t("Cancel")],
      );
      if (answer !== 0) return;
    }
    consoleLine("Lipo", `Starting lipo operation on ${apps.length} app(s)...`);
    processing = true;
    try {
      const done = await api.lipoApps(
        apps.map((a) => ({ path: a.path, bundleIdentifier: a.bundleIdentifier, name: a.name })),
        prune.value,
      );
      void updateUndoItems();
      const saved = Math.max(0, done.pre - done.post);
      totalSaved += saved;
      const share = done.pre > 0 ? Math.floor((saved / done.pre) * 100) : 0;
      const [savedText, preText, postText] = await api.formatSizes([saved, done.pre, done.post]);
      consoleLine("Lipo", `✓ Completed lipo operation - saved ${savedText ?? ""}`);
      if (done.failures.length > 0) await api.showAlert("critical", t("Action Failed"), done.failures.join("\n"), [t("Okay")]);
      // No savings to tell when no app could be thinned.
      if (done.pre > 0 || done.failures.length === 0) {
        await api.showAlert(
          "informational",
          t("Space Savings: %d%%\nTotal Space Saved: %@", share, savedText ?? ""),
          t("The total space savings between all the lipo'd apps\nSize Before: %@\nSize After: %@", preText ?? "", postText ?? ""),
          [t("Okay")],
        );
      }
      // The sizes in the app list and the estimates of the apps thinned are read again.
      selected = new Set();
      await loadApps();
      await measure(apps.map((a) => a.path));
    } catch (error) {
      await showFailure(error);
    } finally {
      processing = false;
    }
  }
</script>

<div class="toolbar-group control-capsule">
  <ConsoleButton />
  <button bind:this={sortButton} class="with-title" onclick={showSorts}>
    <Symbol name={sortOption.icon} size={13} />
    {t(sortOption.title)}
  </button>
  <button disabled={refreshing} title={t("Refresh")} aria-label={t("Refresh")} onclick={() => void refresh()}>
    <Symbol name="arrow.counterclockwise" size={14} />
  </button>
  <button title={t("See lipo details")} aria-label={t("Info")} onclick={() => {
      closeConsole();
      infoSidebar = !infoSidebar;
    }}>
    <Symbol name="sidebar.trailing" size={14} />
  </button>
</div>

<div class={["view", { dimmed: infoSidebar }]}>
  <div class="search control-capsule">
    <span class="secondary"><Symbol name="magnifyingglass" size={13} /></span>
    <input bind:value={search} placeholder={t("Search...")} spellcheck="false" aria-label={t("Search...")} />
    {#if search !== ""}
      <button class="secondary" onclick={() => (search = "")} aria-label={t("Clear text")} title={t("Clear text")}>
        <Symbol name="xmark.circle.fill" size={13} />
      </button>
    {/if}
  </div>

  {#if visible.length === 0}
    <div class="empty"><p class="title2">{t("No apps available for thinning")}</p></div>
  {:else}
    <div class="stats">
      <span class="monospaced-digits">{t("%lld apps", visible.length)}</span>
      {#if refreshing}<span>{t("Refreshing...")}</span>{/if}
      <span class="spacer"></span>
      {#if lastRefresh !== null}
        <span class="monospaced-digits">{t("Updated %@", relativeTime(lastRefresh, now, language()))}</span>
      {/if}
    </div>
    <div class={["scroll", { "no-indicators": !scrollIndicators.value }]}>
      {#each visible as app (app.path)}
        <LipoRow
          {app}
          selected={selected.has(app.path)}
          estimate={estimates.get(app.path)}
          savingsText={sizeTexts.get(estimates.get(app.path)?.savings ?? -1) ?? ""}
          ontoggle={() => toggle(app.path)}
        />
      {/each}
      <div class="bottom-space"></div>
    </div>
  {/if}

  {#if ticked.length > 0}
    <div class="actions control-capsule">
      <button class="accent" onclick={() => (selected = allSelected ? new Set() : new Set(visible.map((a) => a.path)))}>
        {allSelected ? t("Deselect All") : t("Select All")}
      </button>
      <span class="separator"></span>
      <button class="accent" disabled={processing} onclick={excludeSelected}>
        <Symbol name="minus.circle" size={12} />
        {t("Exclude %lld Selected", ticked.length)}
      </button>
      <span class="separator"></span>
      <button class="accent" disabled={processing} onclick={() => void startLipo()}>
        {#if processing}
          <span class="spinner" role="progressbar"></span>
        {:else}
          <Symbol name="scissors" size={12} />
          {t("Start Lipo")}
        {/if}
      </button>
    </div>
  {/if}
</div>

{#if infoSidebar}
  <LipoSidebar
    excluded={[...excluded]}
    apps={appState.apps}
    totalSaved={sizeTexts.get(totalSaved) ?? ""}
    approximate={sizeTexts.get(approximate) ?? ""}
    onclose={() => (infoSidebar = false)}
    onunexclude={unexclude}
  />
{/if}

{#if !warning.value}
  <StandardSheet title={t("Important")} width={500} height={300} onclose={() => (warning.value = true)}>
    {#snippet content()}
      <p class="warning-text">
        {t(
          "Bundle thinning (lipo) is an aggressive operation that modifies the binaries within app bundles by removing unused architectures. While generally safe, some applications may experience issues or fail to launch after this process. It is strongly recommended to create a backup of your applications before proceeding, especially for critical or frequently used apps.",
        )}
      </p>
    {/snippet}
    {#snippet actionButtons()}
      <button class="close-button" title={t("Dismiss")} onclick={() => (warning.value = true)}>
        <Symbol name="x.circle.fill" size={13} />
        {t("Close")}
      </button>
    {/snippet}
  </StandardSheet>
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
    padding: 52px 20px 0;
    transition: opacity 0.2s var(--ease);
  }
  .view.dimmed {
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
  .empty {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--secondary-text);
  }
  .title2 {
    font-size: var(--font-title2);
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
    display: flex;
    align-items: center;
    gap: 6px;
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
  .warning-text {
    margin: 0;
    line-height: 1.4;
  }
  .close-button {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 12px;
    border-radius: 8px;
    background: color-mix(in srgb, var(--primary-text) 10%, transparent);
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
</style>
