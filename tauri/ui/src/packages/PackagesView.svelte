<!-- The Packages page (port of Views/PackageView.swift): the packages of other vendors than
     Apple installed by the macOS Installer, with search, sort menu, their details and Bill of
     Materials, Forget (receipts to the Trash), removal of their files and Uninstall. -->
<script lang="ts">
  import { consoleLine } from "../lib/console.svelte";
  import ConsoleButton from "../lib/ConsoleButton.svelte";
  import { onDestroy, onMount, untrack } from "svelte";
  import Symbol from "../lib/Symbol.svelte";
  import { api, type PackageRow as Package } from "../lib/api";
  import { language, t } from "../lib/i18n.svelte";
  import { popupBelow } from "../lib/menu";
  import { showFailure } from "../lib/failure";
  import { pref } from "../lib/prefs.svelte";
  import { confirmedRemoval } from "../lib/removal";
  import { appState } from "../state.svelte";
  import { updateUndoItems } from "../appMenu";
  import { relativeTime } from "../files/fileList";
  import PackageRow from "./PackageRow.svelte";
  import PackageUninstallSheet from "./PackageUninstallSheet.svelte";
  import { SORTS, type SortId, filterPackages } from "./packageList";

  const scrollIndicators = pref("settings.interface.scrollIndicators");

  let packages = $state<Package[]>([]);
  let loading = $state(false);
  let lastRefresh = $state<number | null>(null);
  let now = $state(Date.now());
  let search = $state("");
  let sort = $state<SortId>("name");
  let expanded = $state(new Set<string>());
  /** The files still there of each package read so far; null while they are read. */
  let files = $state(new Map<string, string[] | null>());
  let busy = $state(new Set<string>());
  let sizeTexts = $state(new Map<number, string>());
  let uninstalling = $state<{ pkg: Package; files: string[] | null } | null>(null);
  let sortButton: HTMLButtonElement | undefined = $state();
  /** The listing running; the files of an earlier one are ignored. */
  let run = 0;

  const sortOption = $derived(SORTS.find((s) => s.id === sort) ?? SORTS[0]);
  const visible = $derived(filterPackages(packages, search, sort, language()));

  // The texts of the sizes (ByteCountFormatter, on the Rust side).
  $effect(() => {
    const wanted = [...new Set(packages.map((p) => p.totalSize))].filter((s) => s > 0 && !sizeTexts.has(s));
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

  async function refresh() {
    const current = ++run;
    consoleLine("Packages", "Refreshing packages...");
    loading = true;
    packages = [];
    files = new Map();
    try {
      const list = await api.listPackages();
      if (current !== run) return;
      packages = list;
      lastRefresh = Date.now();
      consoleLine("Packages", `✓ Loaded ${list.length} packages`);
      // The rows left open show their files again.
      for (const id of expanded) if (list.some((p) => p.id === id)) void loadFiles(id);
    } catch (error) {
      await showFailure(error);
    } finally {
      if (current === run) loading = false;
    }
  }

  async function loadFiles(id: string): Promise<string[]> {
    const current = run;
    files = new Map(files).set(id, files.get(id) ?? null);
    const found = await api.packageFiles(id).catch(() => [] as string[]);
    if (current === run) files = new Map(files).set(id, found);
    return found;
  }

  let timer: ReturnType<typeof setInterval> | undefined;
  onMount(() => {
    timer = setInterval(() => (now = Date.now()), 1000);
    void refresh();
  });
  onDestroy(() => clearInterval(timer));

  // Tools › Refresh (`PackagesViewShouldRefresh`), or receipts put back by Undo Removal.
  const refreshAtMount = untrack(() => appState.refresh.packages);
  $effect(() => {
    if (appState.refresh.packages !== refreshAtMount) untrack(() => void refresh());
  });

  function showSorts(event: MouseEvent) {
    event.stopPropagation();
    if (!sortButton) return;
    void popupBelow(
      sortButton,
      SORTS.map((s) => ({ text: t(s.title), action: () => (sort = s.id) })),
    );
  }

  function toggleExpansion(id: string) {
    const next = new Set(expanded);
    if (next.has(id)) next.delete(id);
    else {
      next.add(id);
      if (!files.has(id)) void loadFiles(id);
    }
    expanded = next;
  }

  function setBusy(id: string, value: boolean) {
    const next = new Set(busy);
    if (value) next.add(id);
    else next.delete(id);
    busy = next;
  }

  /** The package leaves the list (its receipts are gone). */
  function drop(id: string) {
    packages = packages.filter((p) => p.id !== id);
    const open = new Set(expanded);
    open.delete(id);
    expanded = open;
    const known = new Map(files);
    known.delete(id);
    files = known;
  }

  async function forget(pkg: Package) {
    consoleLine("Packages", `Starting forget operation for ${pkg.displayName}...`);
    setBusy(pkg.id, true);
    try {
      const result = await api.forgetPackage(pkg.id);
      void updateUndoItems();
      if (result.appStillExists) {
        const [bundle, path] = result.appStillExists;
        await api.showAlert(
          "warning",
          t("App Bundle Still Exists"),
          t(
            "The app '%@' still exists in %@. Please use the Apps tab to fully remove the app and its related files first, then return here to forget the package.",
            bundle,
            path,
          ),
          [t("Okay")],
        );
      } else if (result.forgotten) {
        consoleLine("Packages", `✓ Completed forget operation for ${pkg.displayName}`);
        drop(pkg.id);
      } else {
        await api.showAlert(
          "critical",
          t("Forget Failed"),
          t("Failed to forget package '%@'. The package may require additional permissions or may not exist.", pkg.displayName),
          [t("Okay")],
        );
      }
    } catch (error) {
      await showFailure(error);
    } finally {
      setBusy(pkg.id, false);
    }
  }

  /** `prepareUninstall`: the sheet, shown while the files are read; with no file left, an offer
   * to forget the package instead. */
  async function uninstall(pkg: Package) {
    consoleLine("Packages", `Starting uninstall operation for ${pkg.displayName}...`);
    uninstalling = { pkg, files: null };
    const found = await loadFiles(pkg.id);
    if (uninstalling?.pkg.id !== pkg.id) return;
    if (found.length > 0) {
      uninstalling = { pkg, files: found };
      return;
    }
    uninstalling = null;
    const answer = await api.showAlert(
      "informational",
      t("No Files Found"),
      t(
        "No files found to uninstall for package '%@'.\n\nWould you like to forget this package? This will remove it from system records only.",
        pkg.displayName,
      ),
      [t("Okay"), t("Cancel")],
    );
    if (answer === 0) await forget(pkg);
  }

  /** `performFullUninstall`: the files ticked and the receipts to the Trash. */
  async function confirmUninstall(pkg: Package, chosen: string[]) {
    uninstalling = null;
    setBusy(pkg.id, true);
    try {
      const result = await api.removePackageFiles(pkg.id, chosen, true);
      void updateUndoItems();
      const filesFailed = result.gone.length < chosen.length;
      if (result.forgotten) drop(pkg.id);
      else void loadFiles(pkg.id);
      if (filesFailed || !result.forgotten) {
        let message = t("Failed to fully uninstall package '%@'.", pkg.displayName);
        if (filesFailed) message += " " + t("Some files could not be deleted.");
        if (!result.forgotten) message += " " + t("Receipt files could not be removed.");
        await api.showAlert("critical", t("Uninstall Failed"), message, [t("Okay")]);
      }
    } catch (error) {
      await showFailure(error);
    } finally {
      setBusy(pkg.id, false);
    }
  }

  /** Remove (one file) or Remove All of a row. */
  async function removeFiles(pkg: Package, chosen: string[], all: boolean) {
    if (!(await confirmedRemoval())) return;
    setBusy(pkg.id, true);
    try {
      const result = await api.removePackageFiles(pkg.id, chosen, false);
      void updateUndoItems();
      await loadFiles(pkg.id);
      if (result.gone.length < chosen.length) {
        const message = all
          ? t("Failed to remove some or all package files. Some files may require additional permissions or may not exist.")
          : t("Failed to remove '%@'. The file may require additional permissions or may not exist.", chosen[0] ?? "");
        await api.showAlert("critical", t("Removal Failed"), message, [t("Okay")]);
      }
    } catch (error) {
      await showFailure(error);
    } finally {
      setBusy(pkg.id, false);
    }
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

  {#if loading && packages.length === 0}
    <div class="empty">
      <span class="spinner" role="progressbar" aria-label={t("Loading packages...")}></span>
      <p class="title2">{t("Loading packages...")}</p>
    </div>
  {:else if visible.length === 0}
    <div class="empty">
      <p class="title2">{t("No packages found")}</p>
    </div>
  {:else}
    <div class="stats">
      <span class="monospaced-digits">{t("%lld packages", visible.length)}</span>
      {#if loading}<span>{t("Loading...")}</span>{/if}
      <span class="spacer"></span>
      {#if lastRefresh !== null}
        <span class="monospaced-digits">{t("Updated %@", relativeTime(lastRefresh, now, language()))}</span>
      {/if}
    </div>

    <div class={["scroll", { "no-indicators": !scrollIndicators.value }]}>
      {#each visible as pkg (pkg.id)}
        <PackageRow
          {pkg}
          {sort}
          expanded={expanded.has(pkg.id)}
          files={files.get(pkg.id) ?? null}
          busy={busy.has(pkg.id)}
          sizeText={sizeTexts.get(pkg.totalSize) ?? ""}
          scrollIndicators={!!scrollIndicators.value}
          ontoggle={() => toggleExpansion(pkg.id)}
          onforget={() => void forget(pkg)}
          onuninstall={() => void uninstall(pkg)}
          onremove={(chosen, all) => void removeFiles(pkg, chosen, all)}
        />
      {/each}
      <div class="bottom-space"></div>
    </div>
  {/if}
</div>

{#if uninstalling}
  {const current = $derived(uninstalling)}
  <PackageUninstallSheet
    pkg={current.pkg}
    files={current.files}
    onconfirm={(chosen) => void confirmUninstall(current.pkg, chosen)}
    oncancel={() => (uninstalling = null)}
  />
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
    gap: 8px;
  }
  .scroll.no-indicators {
    scrollbar-width: none;
  }
  .scroll.no-indicators::-webkit-scrollbar {
    display: none;
  }
  .bottom-space {
    height: 20px;
    flex: none;
  }
</style>
