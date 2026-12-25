<!-- The Services page (port of Views/DaemonView.swift): launch agents, daemons and XPC services
     with their state, a search and a filter, the orphaned services and their removal, and
     Start/Stop/Restart/Remove for each. -->
<script lang="ts">
  import { consoleLine } from "../lib/console.svelte";
  import ConsoleButton from "../lib/ConsoleButton.svelte";
  import { onDestroy, onMount, untrack } from "svelte";
  import Symbol from "../lib/Symbol.svelte";
  import { api, type ServiceRow } from "../lib/api";
  import { showFailure } from "../lib/failure";
  import { language, t } from "../lib/i18n.svelte";
  import { popupBelow } from "../lib/menu";
  import { pref } from "../lib/prefs.svelte";
  import { appState, loadApps } from "../state.svelte";
  import { updateUndoItems } from "../appMenu";
  import { relativeTime } from "../files/fileList";
  import LaunchItemRow from "./LaunchItemRow.svelte";
  import { FILTERS, type FilterId, filterServices, isLoaded, listed, orphanText } from "./serviceList";

  const scrollIndicators = pref("settings.interface.scrollIndicators");

  let rows = $state<ServiceRow[]>([]);
  let loading = $state(false);
  let lastRefresh = $state<number | null>(null);
  let now = $state(Date.now());
  let filter = $state<FilterId>("all");
  let search = $state("");
  let removingOrphans = $state(false);
  /** Services with an action or a confirmation pending (their buttons are off). */
  let busy = $state(new Set<number>());
  let filterButton: HTMLButtonElement | undefined = $state();

  const filterOption = $derived(FILTERS.find((f) => f.id === filter) ?? FILTERS[0]);
  const visible = $derived(filterServices(rows, search, filter, language()));
  const orphans = $derived(listed(rows).filter((r) => r.orphanReason !== null));
  const loadedCount = $derived(visible.filter(isLoaded).length);
  const visibleOrphans = $derived(visible.filter((r) => r.orphanReason !== null).length);

  async function refresh() {
    consoleLine("Services", "Refreshing launch services...");
    loading = true;
    try {
      // The apps of the list are the second source of the orphan rules, next to LaunchServices.
      if (!appState.appsLoaded) await loadApps().catch(() => {});
      rows = await api.launchServices(appState.apps.map((a) => a.bundleIdentifier));
      lastRefresh = Date.now();
      consoleLine("Services", `✓ Loaded ${rows.length} launch services`);
      const found = rows.filter((r) => r.orphanReason !== null && !r.label.startsWith("com.apple."));
      if (found.length > 0) consoleLine("Services", `⚠️ ${found.length} orphaned service(s): ${found.map((r) => r.label).join(", ")}`);
    } catch (error) {
      await showFailure(error);
    } finally {
      loading = false;
      busy = new Set();
    }
  }

  let timer: ReturnType<typeof setInterval> | undefined;
  onMount(() => {
    timer = setInterval(() => (now = Date.now()), 1000);
    void refresh();
  });
  onDestroy(() => clearInterval(timer));

  // Tools › Refresh (`DaemonViewShouldRefresh`), or property lists put back by Undo Removal.
  const refreshAtMount = untrack(() => appState.refresh.services);
  $effect(() => {
    if (appState.refresh.services !== refreshAtMount) untrack(() => void refresh());
  });

  function showFilters(event: MouseEvent) {
    event.stopPropagation();
    if (!filterButton) return;
    void popupBelow(
      filterButton,
      FILTERS.map((f) => ({ text: t(f.title), action: () => (filter = f.id) })),
    );
  }

  function setBusy(id: number, on: boolean) {
    const next = new Set(busy);
    if (on) next.add(id);
    else next.delete(id);
    busy = next;
  }

  /** `OrphanServiceRemover.report`. */
  async function report(result: Awaited<ReturnType<typeof api.removeLaunchServices>>) {
    if (result.failures.length > 0) {
      const lines = result.failures.map((f) =>
        f.label === null ? t("Some property lists could not be moved to the Trash.") : `${f.label}: ${f.detail ?? t("still registered")}`,
      );
      await api.showAlert("critical", t("Action Failed"), lines.join("\n"), [t("Okay")]);
      return;
    }
    if (result.submittedByServiceManagement) {
      const choice = await api.showAlert(
        "informational",
        t("Orphaned Services Removed"),
        t("macOS may keep showing them in System Settings for a while. You can turn them off there."),
        [t("Open System Settings"), t("Cancel")],
      );
      if (choice === 0) void api.openLoginItems();
    }
  }

  async function removeServices(items: ServiceRow[]) {
    const result = await api.removeLaunchServices(
      items.map((r) => r.id),
      items.map((r) => r.label),
    );
    void updateUndoItems();
    await report(result);
  }

  async function confirmRemoveOrphans() {
    const items = orphans;
    if (items.length === 0 || removingOrphans) return;
    removingOrphans = true;
    try {
      const list = items.map((r) => `• ${r.label}`).join("\n");
      const message =
        t(
          "These services belong to an app or a program that no longer exists. PwareCleaner will stop them and move their property lists to the Trash (you can restore them from the deletion history):",
        ) +
        "\n\n" +
        list;
      const choice = await api.showAlert("warning", t("Remove Orphaned Services"), message, [t("Remove"), t("Cancel")]);
      if (choice !== 0) return;
      await removeServices(items);
    } catch (error) {
      await showFailure(error);
    } finally {
      removingOrphans = false;
    }
    void refresh();
  }

  /** `removeWithPropertyList`: one service, stopped, its property list to the Trash. */
  async function removeWithPropertyList(row: ServiceRow) {
    if (busy.has(row.id)) return;
    setBusy(row.id, true);
    const reason = row.orphanReason ? orphanText(row.orphanReason) + "\n\n" : "";
    const choice = await api.showAlert(
      "warning",
      row.orphanReason ? t("Remove Orphaned Service") : t("Remove"),
      row.label + "\n\n" + reason + t("PwareCleaner will stop it and move its property list to the Trash (you can restore it from the deletion history)."),
      [t("Remove"), t("Cancel")],
    );
    if (choice !== 0) {
      setBusy(row.id, false);
      return;
    }
    try {
      await removeServices([row]);
    } catch (error) {
      await showFailure(error);
    }
    void refresh();
  }

  const ACTION_TITLES = { unload: "Stop", kickstart: "Restart", load: "Start", remove: "Remove" } as const;

  /** `performLaunchctlAction`: Stop and Remove are confirmed first. */
  async function perform(row: ServiceRow, action: keyof typeof ACTION_TITLES) {
    if (busy.has(row.id)) return;
    setBusy(row.id, true);
    const title = t(ACTION_TITLES[action]);
    if (action === "unload" || action === "remove") {
      const message = action === "unload" ? t("Are you sure you want to stop '%@'?", row.label) : t("Are you sure you want to remove '%@'?", row.label);
      const choice = await api.showAlert("warning", title, message, [title, t("Cancel")]);
      if (choice !== 0) {
        setBusy(row.id, false);
        return;
      }
    }
    try {
      await api.launchServiceAction(row.id, row.label, action);
      setTimeout(() => void refresh(), 500);
    } catch (error) {
      setBusy(row.id, false);
      await api.showAlert("critical", t("Action Failed"), `${title} – ${row.label}:\n${String(error)}`, [t("Okay")]);
    }
  }
</script>

<div class="toolbar-group control-capsule">
  <ConsoleButton />
  <button bind:this={filterButton} class="with-title" onclick={showFilters}>
    <Symbol name={filterOption.icon} size={13} />
    {t(filterOption.title)}
  </button>
  {#if orphans.length > 0}
    <button
      class="with-title"
      disabled={loading || removingOrphans}
      title={t("Remove the services whose app or program no longer exists")}
      onclick={() => void confirmRemoveOrphans()}
    >
      <Symbol name="trash" size={13} />
      {t("Remove Orphans (%lld)", orphans.length)}
    </button>
  {/if}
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

  {#if loading}
    <div class="empty">
      <span class="spinner" role="progressbar" aria-label={t("Loading launch services...")}></span>
      <p class="title2">{t("Loading launch services...")}</p>
    </div>
  {:else if visible.length === 0}
    <div class="empty">
      <Symbol name={filterOption.icon} size={48} />
      <p class="title2">{rows.length === 0 ? t("No launch services found") : t("No items match the current filters")}</p>
      {#if search !== ""}
        <p class="caption">{t("Try adjusting your search or filters")}</p>
      {/if}
    </div>
  {:else}
    <div class="stats">
      <span class="monospaced-digits">{t("%lld services", visible.length)}</span>
      {#if filter === "all" && rows.length > 0}
        <span>•</span>
        <span class="monospaced-digits blue">{t("%lld loaded", loadedCount)}</span>
        <span>•</span>
        <span class="monospaced-digits orange">{t("%lld not loaded", visible.length - loadedCount)}</span>
        {#if visibleOrphans > 0}
          <span>•</span>
          <button class="monospaced-digits red" title={t("Show only the orphaned services")} onclick={() => (filter = "orphaned")}>
            {t("%lld orphaned", visibleOrphans)}
          </button>
        {/if}
      {/if}
      <span class="spacer"></span>
      {#if lastRefresh !== null}
        <span class="monospaced-digits">{t("Updated %@", relativeTime(lastRefresh, now, language()))}</span>
      {/if}
    </div>

    <div class={["scroll", { "no-indicators": !scrollIndicators.value }]} role="list">
      {#each visible as row (row.id)}
        <LaunchItemRow
          {row}
          busy={busy.has(row.id)}
          onaction={(action) => void perform(row, action)}
          onremove={() => void removeWithPropertyList(row)}
        />
      {/each}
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
  .stats button {
    font-size: var(--font-caption);
  }
  .spacer {
    flex: 1;
  }
  .blue {
    color: var(--blue);
  }
  .orange {
    color: var(--orange);
  }
  .red {
    color: var(--red);
  }
  .empty {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 10px;
    color: var(--secondary-text);
    text-align: center;
  }
  .empty p {
    margin: 0;
  }
  .title2 {
    font-size: var(--font-title2);
  }
  .caption {
    font-size: var(--font-caption);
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
    gap: 8px;
    padding-bottom: 20px;
  }
  .scroll.no-indicators {
    scrollbar-width: none;
  }
  .scroll.no-indicators::-webkit-scrollbar {
    display: none;
  }
</style>
