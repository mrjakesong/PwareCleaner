<!-- The files of an app and their removal (port of Views/FilesView/FilesView.swift and
     FileListView.swift): the search of the files, the list (simple or by category), the
     buttons of the toolbar, the details sidebar, and the removal of the ticked files. -->
<script lang="ts">
  import { closeConsole, consoleLine } from "../lib/console.svelte";
  import ConsoleButton from "../lib/ConsoleButton.svelte";
  import { onDestroy, onMount, untrack } from "svelte";
  import Symbol from "../lib/Symbol.svelte";
  import { closesOnEscape } from "../lib/escape";
  import { api, type AppRow, type FileRow, type FilesFound } from "../lib/api";
  import { language, t } from "../lib/i18n.svelte";
  import { getPref, pref } from "../lib/prefs.svelte";
  import { confirmedRemoval } from "../lib/removal";
  import { showFailure } from "../lib/failure";
  import { brewErrorText } from "../brew/brewState.svelte";
  import { appState, closeApp, forgetApp, rowForPath, showAppInFiles } from "../state.svelte";
  import { updateUndoItems } from "../appMenu";
  import FileCategoryView from "./FileCategoryView.svelte";
  import FileDetailsItem from "./FileDetailsItem.svelte";
  import FilesSidebar from "./FilesSidebar.svelte";
  import InfoButton from "./InfoButton.svelte";
  import TranslationSheet from "./TranslationSheet.svelte";
  import CaskAdoption from "../updater/CaskAdoption.svelte";
  import { SORT_OPTIONS, automaticSelection, filterFiles, groupFiles, relativeTime, sizeOf, sortFiles, spotlightGroup } from "./fileList";

  let { app }: { app: AppRow } = $props();

  const sort = pref("settings.general.selectedSort");
  const viewMode = pref("settings.interface.fileListViewMode");
  const warningShown = pref("settings.general.filesWarning");
  const scrollIndicators = pref("settings.interface.scrollIndicators");

  let found = $state<FilesFound | null>(null);
  let files = $state<FileRow[]>([]);
  let selected = $state(new Set<string>());
  let loading = $state(true);
  let loadError = $state<string | null>(null);
  let search = $state("");
  let infoSidebar = $state(getPref("settings.files.showSidebarOnLoad"));
  let collapsed = $state(new Set<string>());
  /** The files only Spotlight found: folded until asked for, or while nothing else is shown. */
  let spotlightOpen = $state<boolean | null>(null);
  let lastRefresh = $state<number | null>(null);
  let now = $state(Date.now());
  let trashError = $state<{ noFullDiskAccess: boolean } | null>(null);
  let removing = $state(false);
  let showWarning = $state(!getPref("settings.general.filesWarning"));
  let sizeTexts = $state(new Map<number, string>());
  /** The search has run for a while: without Full Disk Access macOS may be waiting for an
   * answer to one of its permission requests. */
  let slow = $state(false);
  /** Homebrew removes the cask of the app removed (`isBrewCleanupInProgress`). */
  let brewCleanup = $state(false);
  let showAdoption = $state(false);
  let showLanguages = $state(false);

  const sortOption = $derived(SORT_OPTIONS.find((o) => o.id === sort.value) ?? SORT_OPTIONS[0]!);
  const sorted = $derived(sortFiles(files, sortOption.id, language()));
  const matching = $derived(filterFiles(sorted, search, language()));
  /** The files of the app, then apart what only Spotlight found among other files. */
  const filtered = $derived(matching.filter((f) => !f.bySpotlight));
  const bySpotlight = $derived(spotlightGroup(matching.filter((f) => f.bySpotlight)));
  const spotlightExpanded = $derived(spotlightOpen ?? filtered.length === 0);
  const groups = $derived(groupFiles(filtered));
  /** The ticked files among those shown: the Swift counter put all ticked files over the
   * files shown, so a search could read "9/6". The remove button still says the total. */
  const selectedShown = $derived(filtered.filter((f) => selected.has(f.path)).length);
  const totalSize = $derived(sizeOf(files.filter((f) => !f.bySpotlight)));
  const spotlightSize = $derived(sizeOf(files.filter((f) => f.bySpotlight)));
  const selectedSize = $derived(sizeOf(files.filter((f) => selected.has(f.path))));
  const automatic = $derived(found ? automaticSelection(filtered, found.app.path) : []);
  const allAutomaticSelected = $derived(automatic.every((f) => selected.has(f.path)));

  /** Sizes are written by macOS (NSByteCountFormatter), a few at a time. */
  $effect(() => {
    const wanted = [totalSize, spotlightSize, selectedSize, bySpotlight.totalSize, ...groups.map((g) => g.totalSize)].filter((s) => !sizeTexts.has(s));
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

  /** `showAppInFiles`: the search of the files, with the sensitivity of the sidebar. */
  async function load() {
    loading = true;
    slow = false;
    const slowTimer = setTimeout(() => (slow = true), 10_000);
    loadError = null;
    selected = new Set();
    const path = app.path;
    if (appState.perAppSensitivity[path] === undefined) {
      appState.perAppSensitivity[path] = getPref("settings.general.searchSensitivity");
    }
    consoleLine("Apps", `Searching for files related to ${app.name}...`);
    try {
      const result = await api.appFiles(path, appState.perAppSensitivity[path] ?? null);
      if (path !== app.path) return;
      found = result;
      files = result.files;
      selected = new Set(result.selected);
      lastRefresh = Date.now();
      const own = result.files.filter((f) => !f.bySpotlight);
      const others = result.files.length - own.length;
      const [total] = await api.formatSizes([sizeOf(own)]).catch(() => [""]);
      consoleLine("Apps", `✓ Found ${own.length} items (${total ?? ""})${others > 0 ? `, and ${others} other files found by Spotlight` : ""}`);
    } catch (error) {
      loadError = String(error);
    } finally {
      clearTimeout(slowTimer);
      loading = false;
    }
  }

  let timer: ReturnType<typeof setInterval> | undefined;
  onMount(() => {
    void load();
    timer = setInterval(() => (now = Date.now()), 1000);
  });
  onDestroy(() => {
    clearInterval(timer);
    appState.selectedFiles = [];
    appState.foundFiles = [];
  });

  // Tools › Refresh, or files put back by Undo Removal: the search runs again.
  const refreshAtMount = untrack(() => appState.refresh.files);
  $effect(() => {
    if (appState.refresh.files !== refreshAtMount) untrack(() => void load());
  });
  // The Tools menu acts on the ticked files.
  $effect(() => {
    appState.selectedFiles = [...selected];
  });
  // Help › Export Debug Info writes every file found with its size.
  $effect(() => {
    appState.foundFiles = files.map((f): [string, number] => [f.path, f.size]);
  });

  function toggle(file: FileRow) {
    const next = new Set(selected);
    if (next.has(file.path)) next.delete(file.path);
    else next.add(file.path);
    selected = next;
  }

  /** "Select All" / "Deselect All" of the bottom bar. */
  function toggleAll() {
    if (allAutomaticSelected) {
      selected = new Set();
    } else {
      // Personal folders, shared data and loose matches are ticked one by one.
      selected = new Set([...selected, ...automatic.map((f) => f.path)]);
    }
  }

  /** The box of a category. Ticking it leaves out what "Select All" leaves out: the Swift
   * app ticked every file of the category, personal folders and files in the Trash included. */
  function toggleCategory(groupFiles: FileRow[], allSelected: boolean) {
    const next = new Set(selected);
    if (allSelected) {
      for (const f of groupFiles) next.delete(f.path);
    } else if (found) {
      for (const f of automaticSelection(groupFiles, found.app.path)) next.add(f.path);
    }
    selected = next;
  }

  function toggleCollapsed(id: string) {
    const next = new Set(collapsed);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    collapsed = next;
  }

  async function unlink(file: FileRow) {
    if (!found) return;
    try {
      await api.unlinkFile(found.app.path, file.path);
    } catch (error) {
      await showFailure(error);
      return;
    }
    files = files.filter((f) => f.path !== file.path);
    const next = new Set(selected);
    next.delete(file.path);
    selected = next;
  }

  /** The warning shown the first time. */
  function closeWarning() {
    warningShown.value = true;
    showWarning = false;
  }
  $effect(() => {
    if (showWarning) return closesOnEscape(closeWarning);
  });

  function cycleSort() {
    const index = SORT_OPTIONS.findIndex((o) => o.id === sortOption.id);
    sort.value = SORT_OPTIONS[(index + 1) % SORT_OPTIONS.length]!.id;
  }

  /** `handleUninstallAction`. */
  async function uninstall() {
    if (!found || removing) return;
    const info = found.app;
    const allowed = await api.confirmRemoval(info.path, info.bundleIdentifier, {
      systemTitle: t("Cannot remove system apps"),
      systemMessage: t("This app is protected by macOS and cannot be removed."),
      protectedTitle: t("Cannot remove protected apps"),
      protectedMessage: t("This app is protected. You can choose which apps are protected in Settings > General."),
      ok: t("OK"),
      openTitle: t("“%@” is open", info.name),
      openMessage: t("Running apps are protected. Quit the app before removing its files, or choose Remove Anyway: PwareCleaner will ask the app to quit first."),
      removeAnyway: t("Remove Anyway"),
      cancel: t("Cancel"),
    });
    if (!allowed) return;
    if (!(await confirmedRemoval())) return;
    removing = true;
    consoleLine("Apps", `Starting deletion for ${info.name}...`);
    try {
      const result = await api.removeAppFiles(info.path, info.bundleIdentifier, info.name, info.wrapped, [...selected]);
      void updateUndoItems();
      consoleLine("Apps", result.error ? `✓ Completed partial deletion for ${info.name}` : `✓ Completed full deletion for ${info.name}`);
      const gone = new Set(result.gone);
      files = files.filter((f) => !gone.has(f.path));
      // After a failure, what could not be removed stays ticked, ready to be tried again.
      selected = result.error ? new Set([...selected].filter((path) => !gone.has(path))) : new Set();
      trashError = result.error ? { noFullDiskAccess: result.noFullDiskAccess } : null;
      if (result.appRemoved) forgetApp(app.path);
      // With "Homebrew cleanup" on, Homebrew forgets the cask of an app removed (or opened from
      // the Trash), its zap files with it, before the next app.
      const cask = info.cask;
      if (getPref("settings.general.brew") && (result.appRemoved || info.path.includes("/.Trash/")) && cask !== null) {
        brewCleanup = true;
        try {
          await api.brewUninstall(cask, true, true, false);
        } catch (error) {
          // The app is gone, but Homebrew still lists its cask.
          console.error(`Homebrew cleanup failed for ${cask}:`, error);
          await api.showAlert("critical", t("Uninstall Error"), brewErrorText(error), [t("Okay")]);
        } finally {
          brewCleanup = false;
        }
      }
      // After a failure the view stays, with what is left and "View Error": the next app, the
      // start view or, in one-shot mode, quitting would hide that something was not removed.
      if (!result.error) nextExternalApp(result.appRemoved);
    } catch (error) {
      console.error(error);
      trashError = { noFullDiskAccess: false };
    } finally {
      removing = false;
    }
  }

  /** `processNextExternalApp`: the next app sent from outside or ticked, if any. */
  function nextExternalApp(appRemoved: boolean) {
    appState.externalPaths = appState.externalPaths.filter((p) => p !== app.path);
    const next = appState.externalPaths[0];
    if (next) {
      showAppInFiles(rowForPath(next));
      return;
    }
    if (appRemoved) closeApp();
    // One-shot mode: quit after removing an app opened from outside, alone.
    if (getPref("settings.general.oneshot") && appState.externalMode && !appState.multiMode) {
      void api.quitApp();
    }
  }

  /** The minus button of an app waiting in the bottom bar (`removePath`). */
  function dropExternal(path: string) {
    appState.externalPaths = appState.externalPaths.filter((p) => p !== path);
    if (appState.appInfo?.path !== path) return;
    const next = appState.externalPaths[0];
    if (next) showAppInFiles(rowForPath(next));
    else closeApp();
  }

  /** The Options menu of the sidebar (`ExtraOptions`). */
  async function option(choice: "adopt" | "lipo" | "autoPrune" | "chooseLanguages") {
    if (!found) return;
    const info = found.app;
    if (choice === "adopt") {
      showAdoption = true;
    } else if (choice === "chooseLanguages") {
      showLanguages = true;
    } else if (choice === "lipo") {
      const arm = await api.machineIsArm().catch(() => true);
      const answer = await api.showAlert(
        "informational",
        t("App Lipo"),
        t("PwareCleaner will strip the %@ architecture from %@'s executable file to save space. Would you like to proceed?", arm ? "intel" : "arm64", info.name),
        [t("Okay"), t("Cancel")],
      );
      if (answer !== 0) return;
      consoleLine("Lipo", `Starting lipo operation on 1 app(s)...`);
      const done = await api.lipoApps([{ path: info.path, bundleIdentifier: info.bundleIdentifier, name: info.name }], false);
      void updateUndoItems();
      void load();
      if (done.failures.length > 0) await api.showAlert("critical", t("Action Failed"), done.failures.join("\n"), [t("Okay")]);
    } else {
      const answer = await api.showAlert(
        "warning",
        t("Prune Translations"),
        t("This will remove all unused language translation files except your macOS language"),
        [t("Okay"), t("Cancel")],
      );
      if (answer !== 0) return;
      await pruned(await api.autoPruneLanguages(info.path, info.name));
    }
  }

  async function pruned(result: { removed: number; kept: number; error: string | null }) {
    void updateUndoItems();
    if (result.error) {
      await api.showAlert("critical", t("Prune Failed"), t("Failed to prune translations: %@", result.error), [t("Okay")]);
      return;
    }
    await api.showAlert("informational", t("Translations Pruned"), `${t("%lld languages removed.", result.removed)} ${t("%lld languages kept.", result.kept)}`, [t("Okay")]);
  }

  async function chooseLanguages(codes: string[]) {
    showLanguages = false;
    if (!found) return;
    await pruned(await api.pruneLanguages(found.app.path, found.app.name, codes));
  }

  function changeSensitivity(level: number) {
    appState.perAppSensitivity[app.path] = level;
    void load();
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
  <button onclick={() => void load()} title={t("Refresh")} aria-label={t("Refresh")}>
    <Symbol name="arrow.counterclockwise" size={14} />
  </button>
  <button
    onclick={() => {
      closeConsole();
      infoSidebar = !infoSidebar;
    }}
    title={t("See app details")}
    aria-label={t("Info")}
  >
    <Symbol name="sidebar.trailing" size={14} />
  </button>
</div>

<div class="view">
  {#if loading}
    <div class="center column">
      <div class="spinner" role="progressbar" aria-label={t("Loading files...")}></div>
      {#if slow && appState.fullDiskAccess === false}
        <p class="hint">{t("Permissions Missing")}</p>
        <button class="accent" onclick={() => void api.openFullDiskAccessSettings()}>{t("Open Full Disk Access Settings")}</button>
      {/if}
    </div>
  {:else if loadError}
    <div class="center message">{loadError}</div>
  {:else if files.length === 0 && brewCleanup}
    <div class="center message brew-cleanup">
      <span class="spinner" role="progressbar" aria-label={t("Running homebrew cleanup")}></span>
      {t("Running homebrew cleanup")}
    </div>
  {:else if files.length === 0}
    <div class="center message">
      {appState.externalMode ? t("Sentinel Monitor found no other files to remove") : t("There are no files to remove")}
    </div>
  {:else}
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
        <span>{selectedShown}/{t("%lld files", filtered.length)}</span>
        {#if lastRefresh !== null}
          <span class="monospaced-digits">{t("Updated %@", relativeTime(lastRefresh, now, language()))}</span>
        {/if}
      </div>

      <div class={["scroll", { "no-indicators": !scrollIndicators.value }]}>
        {#if viewMode.value === "Simple"}
          <div role="list">
            {#each filtered as file, index (file.path)}
              <FileDetailsItem {file} selected={selected.has(file.path)} ontoggle={() => toggle(file)} onunlink={unlink} />
              {#if index < filtered.length - 1}<div class="divider"></div>{/if}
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
                onunlink={unlink}
              />
              {#if index < groups.length - 1}<div class="divider group-divider"></div>{/if}
            {/each}
          </div>
        {/if}
        {#if bySpotlight.files.length > 0}
          {#if filtered.length > 0}<div class="divider"></div>{/if}
          <FileCategoryView
            group={bySpotlight}
            sizeText={sizeText(bySpotlight.totalSize)}
            expanded={spotlightExpanded}
            {selected}
            ontoggleexpand={() => (spotlightOpen = !spotlightExpanded)}
            ontoggle={toggle}
            onunlink={unlink}
          />
        {/if}
        <div class="bottom-space"></div>
      </div>

      {#if trashError}
        <div class="trash-error">
          <InfoButton text={trashErrorText(trashError.noFullDiskAccess)} color="var(--orange)" label={t("View Error")} warning />
        </div>
      {/if}
    </div>

    {#if selected.size > 0}
      <div class="actions control-capsule">
        <button class="accent" onclick={toggleAll}>{allAutomaticSelected ? t("Deselect All") : t("Select All")}</button>
        <span class="separator"></span>
        <button class="accent delete" onclick={() => void uninstall()} disabled={removing}>
          <Symbol name="trash" size={13} />
          {t("Delete %@", sizeText(selectedSize))}
        </button>
      </div>
    {/if}
  {/if}

  {#if appState.externalPaths.length > 0}
    <div class="external">
      {#each appState.externalPaths as path (path)}
        <span class="external-app">
          <button class="link" onclick={() => showAppInFiles(rowForPath(path))}>
            {(path.split("/").pop() ?? path).replace(/\.app$/, "")}
          </button>
          <button class="minus" onclick={() => dropExternal(path)} aria-label={t("Remove")} title={t("Remove")}>
            <Symbol name="minus.circle" size={11} />
          </button>
        </span>
      {/each}
    </div>
  {/if}

  {#if infoSidebar && found}
    <FilesSidebar
      app={found.app}
      totalText={sizeText(totalSize)}
      spotlightText={spotlightSize > 0 ? sizeText(spotlightSize) : null}
      sensitivity={appState.perAppSensitivity[app.path] ?? 0}
      onsensitivity={changeSensitivity}
      onclose={() => (infoSidebar = false)}
      onoption={(choice) => void option(choice)}
    />
  {/if}
  {#if showAdoption && found}
    <CaskAdoption
      path={found.app.path}
      appName={found.app.name}
      sheet
      onclose={() => (showAdoption = false)}
      onadopted={() => {
        showAdoption = false;
        void load();
      }}
    />
  {/if}
  {#if showLanguages && found}
    <TranslationSheet appName={found.app.name} appPath={found.app.path} onconfirm={(codes) => void chooseLanguages(codes)} oncancel={() => (showLanguages = false)} />
  {/if}
</div>

{#if showWarning}
  <div class="sheet-backdrop">
    <div class="sheet" role="dialog" aria-modal="true" aria-labelledby="files-warning-title">
      <h3 id="files-warning-title">{t("Important")}</h3>
      <div class="sheet-divider"></div>
      <p>{t("Always confirm the files marked for removal. In rare cases, unrelated files may be found when app names are too similar.")}</p>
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
    /* Under the toolbar of the window, as SwiftUI lays out the page (52 points). */
    padding-top: 52px;
  }
  .center {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .column {
    flex-direction: column;
    gap: 12px;
  }
  .hint {
    margin: 0;
    color: var(--secondary-text);
  }
  .message {
    font-size: var(--font-title2);
    color: var(--secondary-text);
    padding: 0 40px;
    text-align: center;
  }
  .brew-cleanup {
    gap: 12px;
  }
  .brew-cleanup .spinner {
    width: 18px;
    height: 18px;
    border-width: 2px;
  }
  .spinner {
    width: 28px;
    height: 28px;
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
    justify-content: space-between;
    padding: 16px 0;
    font-size: var(--font-caption);
    color: var(--secondary-text);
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
  .external {
    display: flex;
    gap: 10px;
    padding: 16px;
    overflow-x: auto;
    font-size: var(--font-subheadline);
  }
  .external-app {
    display: flex;
    align-items: center;
    gap: 5px;
    flex: none;
  }
  .link {
    color: var(--accent);
  }
  .minus {
    display: flex;
    color: var(--secondary-text);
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
