<!-- The main window (port of Views/MainWindow.swift): the page menu in the toolbar, then the
     page. Pages not ported yet show their name. -->
<script lang="ts">
  import Symbol from "./lib/Symbol.svelte";
  import { t } from "./lib/i18n.svelte";
  import { popupBelow } from "./lib/menu";
  import { getPref, pref } from "./lib/prefs.svelte";
  import { applyTheme, isDark } from "./lib/theme.svelte";
  import { PAGES, appState, availablePages, checkPermissions, closeApp } from "./state.svelte";
  import PermissionsSheet from "./PermissionsSheet.svelte";
  import BadgeOverlay from "./BadgeOverlay.svelte";
  import UpdateSheet from "./selfupdate/UpdateSheet.svelte";
  import AnnouncementSheet from "./selfupdate/AnnouncementSheet.svelte";
  import { selfUpdate } from "./selfupdate/selfUpdate.svelte";
  import { helper, refreshHelper } from "./settings/helperState.svelte";
  import { api } from "./lib/api";
  import { getName } from "@tauri-apps/api/app";
  import AppSearchView from "./apps/AppSearchView.svelte";
  import MountedVolumeView from "./apps/MountedVolumeView.svelte";
  import FilesView from "./files/FilesView.svelte";
  import OrphansView from "./orphans/OrphansView.svelte";
  import ServicesView from "./services/ServicesView.svelte";
  import PluginsView from "./plugins/PluginsView.svelte";
  import PackagesView from "./packages/PackagesView.svelte";
  import DevelopmentView from "./development/DevelopmentView.svelte";
  import LipoView from "./lipo/LipoView.svelte";
  import HomebrewView from "./brew/HomebrewView.svelte";
  import FileSearchView from "./filesearch/FileSearchView.svelte";
  import HistorySheet from "./history/HistorySheet.svelte";
  import UpdaterView from "./updater/UpdaterView.svelte";
  import ConsolePanel from "./lib/ConsolePanel.svelte";
  import { consoleState } from "./lib/console.svelte";
  import { updateDebugItems, updateToolItems } from "./appMenu";

  const sidebarWidth = pref("settings.general.sidebarWidth");
  const tutorialShown = pref("settings.tutorial.switchUtilitiesShown");
  const page = $derived(PAGES.find((p) => p.id === appState.currentPage) ?? PAGES[0]);
  /** The title of a page, beside the page menu (`TahoeToolbarItem(placement: .navigation)`). */
  const PAGE_TITLES: Partial<Record<string, [string, string]>> = {
    orphans: ["Orphaned Files", "Remaining files and folders from previous applications"],
    services: ["Launch Services Manager", "Manage launch agents, daemons, and XPC services"],
    plugins: ["Plugin Manager", "Manage third-party plugins and extensions"],
    packages: ["Package Manager", "Manage packages installed via macOS Installer"],
    development: ["Development Environments", "Clean stored files and cache for common IDEs"],
    lipo: ["Lipo", "Remove unused architectures from your app binaries to reduce app size"],
    fileSearch: ["File Search", "Search for files and folders with advanced filters"],
    homebrew: ["Homebrew Manager", "Manage Homebrew packages, taps, and maintenance"],
  };
  const pageTitle = $derived(PAGE_TITLES[page.key]);

  $effect(() => {
    // Re-run when the scheme or the custom colours change.
    isDark();
    getPref("settings.interface.customDarkColors");
    getPref("settings.interface.customLightColors");
    applyTheme();
  });
  $effect(() => {
    document.documentElement.dataset.animations = getPref("settings.interface.animationEnabled") ? "on" : "off";
  });
  // Settings > Interface > Glass Effect: "Regular" or "Clear".
  $effect(() => {
    document.documentElement.dataset.glass = getPref("settings.general.glassEffect") === "Clear" ? "clear" : "regular";
  });

  // The Tools menu follows the files ticked.
  $effect(() => {
    void appState.selectedFiles.length;
    void updateToolItems().catch(() => {});
  });
  // Export Updater Debug Log is on the Updates page only.
  $effect(() => {
    void appState.currentPage;
    void updateDebugItems().catch(() => {});
  });

  let pageButton: HTMLButtonElement | undefined = $state();

  // The buttons of a page float at the right of the bar (.toolbar-group of lib/base.css),
  // outside its line: the title is told how much room they take, to stop before them
  // instead of running under them in a narrow window.
  let pageElement: HTMLDivElement | undefined = $state();
  let buttonsWidth = $state(0);
  $effect(() => {
    const root = pageElement;
    if (!root) return;
    let group: Element | null = null;
    const sizes = new ResizeObserver(() => (buttonsWidth = group ? group.getBoundingClientRect().width : 0));
    const find = () => {
      const found = root.querySelector(".toolbar-group");
      if (found === group) return;
      if (group) sizes.unobserve(group);
      group = found;
      if (group) sizes.observe(group);
      else buttonsWidth = 0;
    };
    const tree = new MutationObserver(find);
    tree.observe(root, { childList: true, subtree: true });
    find();
    return () => {
      tree.disconnect();
      sizes.disconnect();
    };
  });

  // Checked once at launch, as the Swift app does.
  void checkPermissions().catch(() => {});

  // The helper (`HelperToolManager.isHelperToolInstalled`): at launch, then each time the
  // window comes back, since the settings window may have changed it.
  let helperChecked = $state(false);
  function checkHelper() {
    void refreshHelper()
      .then(() => (helperChecked = true))
      .catch(() => {});
  }
  checkHelper();
  window.addEventListener("focus", checkHelper);

  let appName = $state("PwareCleaner");
  void getName().then((name) => (appName = name));
  /** The update sheet asked from the badge (the Rust side opens it for a check). */
  let showUpdate = $state(false);
  let showAnnouncement = $state(false);

  function showPageMenu() {
    if (!pageButton) return;
    popupBelow(
      pageButton,
      availablePages().map((p) => ({
        text: t(p.title),
        checked: p.id === appState.currentPage,
        action: () => {
          if (p.id === 0) closeApp();
          appState.currentPage = p.id;
          if (tutorialShown.value) tutorialShown.value = false;
        },
      })),
    );
  }
</script>

<div class="window">
  <div class="toolbar" data-tauri-drag-region style:padding-right="{buttonsWidth > 0 ? buttonsWidth + 24 : 12}px">
    <button
      bind:this={pageButton}
      class="page-button"
      onclick={showPageMenu}
      aria-label={t("Switch Utilities")}
      title={t("Switch Utilities")}
    >
      <Symbol name={page.icon} size={15} />
    </button>
    {#if tutorialShown.value}
      <button class="tutorial" onclick={() => (tutorialShown.value = false)}>
        <Symbol name="arrowshape.left.fill" size={10} />
        {t("Switch Utilities")}
      </button>
    {/if}
    <!-- Notice icons, one at a time (update, announcement, permissions, helper), right after the
         page menu as in the Swift app: always at the same place, whatever the page's title. -->
    {#if selfUpdate.state.updateAvailable}
      <button class="notice" style:--glow="var(--green)" onclick={() => (showUpdate = !showUpdate)} title={t("Update Available")} aria-label={t("Update Available")}>
        <Symbol name="icloud.and.arrow.down.fill" size={16} weight="medium" />
      </button>
    {:else if selfUpdate.state.announcementAvailable}
      <button class="notice" style:--glow="var(--purple)" onclick={() => (showAnnouncement = !showAnnouncement)} title={t("New Feature")} aria-label={t("New Feature")}>
        <Symbol name="sparkles.2" size={16} weight="medium" />
      </button>
    {:else if appState.fullDiskAccess === false}
      <button
        class="notice"
        onclick={() => (appState.showPermissions = !appState.showPermissions)}
        title={t("Permissions Missing")}
        aria-label={t("Permissions Missing")}
      >
        <Symbol name="lock.slash.fill" size={16} weight="medium" />
      </button>
    {:else if helperChecked && !helper.installed}
      <button class="notice" style:--glow="var(--orange)" onclick={() => void api.openSettings(4)} title={t("Helper Not Installed")} aria-label={t("Helper Not Installed")}>
        <Symbol name="gear" size={16} weight="medium" />
      </button>
    {/if}
    {#if pageTitle}
      <div class="page-title" data-tauri-drag-region>
        <span class="title" data-tauri-drag-region>{t(pageTitle[0])}</span>
        <span class="subtitle" data-tauri-drag-region>{t(pageTitle[1])}</span>
      </div>
    {/if}
  </div>
  {#if appState.showPermissions}
    <PermissionsSheet onclose={() => (appState.showPermissions = false)} />
  {/if}
  {#if appState.showDeleteHistory}
    <HistorySheet />
  {/if}
  {#if selfUpdate.state.sheet || showUpdate}
    <UpdateSheet {appName} onclose={() => (showUpdate = false)} />
  {/if}
  {#if showAnnouncement}
    <AnnouncementSheet onclose={() => (showAnnouncement = false)} />
  {/if}

  <div class="page" bind:this={pageElement}>
  {#if page.key === "applications"}
    <div class="applications">
      <div class="sidebar" style:width="{sidebarWidth.value}px">
        <AppSearchView />
      </div>
      <div class="details">
        {#if appState.currentView === "files" && appState.appInfo}
          {#key appState.appInfo.path}
            <FilesView app={appState.appInfo} />
          {/key}
        {:else}
          <MountedVolumeView />
        {/if}
      </div>
    </div>
  {:else if page.key === "orphans"}
    <OrphansView />
  {:else if page.key === "services"}
    <ServicesView />
  {:else if page.key === "plugins"}
    <PluginsView />
  {:else if page.key === "packages"}
    <PackagesView />
  {:else if page.key === "development"}
    <DevelopmentView />
  {:else if page.key === "lipo"}
    <LipoView />
  {:else if page.key === "fileSearch"}
    <FileSearchView />
  {:else if page.key === "homebrew"}
    <HomebrewView />
  {:else if page.key === "updater"}
    <UpdaterView />
  {/if}
  </div>
  <!-- withConsole: below every page but the start view of Apps. -->
  {#if consoleState.show && !(page.key === "applications" && appState.currentView !== "files")}
    <ConsolePanel />
  {/if}
  <BadgeOverlay {helperChecked} onupdate={() => (showUpdate = true)} onannouncement={() => (showAnnouncement = true)} />
</div>

<style>
  .window {
    position: relative;
    display: flex;
    flex-direction: column;
    height: 100%;
    min-width: 900px;
    min-height: 650px;
    background: var(--primary-bg);
  }
  /* The toolbar floats over the content, as with a hidden title bar: the window's buttons
     sit on the left, the page menu after them, all on one line (--titlebar-… in lib/base.css). */
  .toolbar {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    height: var(--titlebar-height);
    display: flex;
    align-items: center;
    gap: 8px;
    padding-left: var(--titlebar-start);
    z-index: 50;
  }
  .page-button {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    border-radius: 16px;
    color: var(--primary-text);
  }
  .page-button:hover {
    background: color-mix(in srgb, var(--primary-text) 10%, transparent);
  }
  .tutorial {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 8px;
    font-size: var(--font-caption);
    color: var(--accent);
    background: var(--secondary-bg);
    border: 1px solid color-mix(in srgb, var(--accent) 50%, transparent);
    border-radius: 6px;
  }
  /* noticeButton: the symbol in its colour, glowing slowly. */
  .notice {
    --glow: var(--red);
    display: flex;
    color: var(--glow);
    animation: glow 1s ease-in-out infinite alternate;
  }
  @keyframes glow {
    from {
      filter: drop-shadow(0 0 1px var(--primary-bg));
    }
    to {
      filter: drop-shadow(0 0 5px var(--glow));
    }
  }
  .page-title {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-width: 0;
    line-height: 1.2;
  }
  .page-title span {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .page-title .title {
    font-size: var(--font-title2);
    font-weight: 700;
  }
  .page-title .subtitle {
    font-size: var(--font-callout);
    color: var(--secondary-text);
  }
  .page {
    flex: 1;
    min-height: 0;
    position: relative;
  }
  .applications {
    display: flex;
    height: 100%;
  }
  .sidebar {
    flex: none;
    position: relative;
    margin: 8px 0 8px 8px;
  }
  .details {
    flex: 1;
    min-width: 0;
    position: relative;
  }
</style>
