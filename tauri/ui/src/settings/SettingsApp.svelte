<!-- The settings window (port of Views/Settings/SettingsWindow.swift): the tabs on the left,
     the version and the permissions at the bottom, the tab on the right. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { getVersion } from "@tauri-apps/api/app";
  import Symbol from "../lib/Symbol.svelte";
  import { api } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import { getPref, pref } from "../lib/prefs.svelte";
  import { applyTheme, isDark } from "../lib/theme.svelte";
  import { checkPermissions } from "../state.svelte";
  import PermissionsSheet from "../PermissionsSheet.svelte";
  import GeneralTab from "./GeneralTab.svelte";
  import InterfaceTab from "./InterfaceTab.svelte";
  import FoldersTab from "./FoldersTab.svelte";
  import UpdateTab from "./UpdateTab.svelte";
  import HelperTab from "./HelperTab.svelte";
  import AboutTab from "./AboutTab.svelte";
  import { helper, refreshHelper, resetBackgroundTasks, setHelper } from "./helperState.svelte";

  const selectedTab = pref("settings.general.selectedTab");
  const scrollIndicators = pref("settings.interface.scrollIndicators");

  // `CurrentTabView`, in its order.
  const TABS = [
    { title: "General", icon: "gear" },
    { title: "Interface", icon: "macwindow" },
    { title: "Folders", icon: "folder" },
    { title: "Update.settingsTab", icon: "cloud" },
    { title: "Helper", icon: "key" },
    { title: "About", icon: "info.circle" },
  ] as const;
  const HELPER = 4;
  const ABOUT = 5;

  let version = $state("");
  let showPermissions = $state(false);

  $effect(() => {
    isDark();
    getPref("settings.interface.customDarkColors");
    getPref("settings.interface.customLightColors");
    applyTheme();
  });
  $effect(() => {
    document.documentElement.dataset.animations = getPref("settings.interface.animationEnabled") ? "on" : "off";
  });

  onMount(() => {
    void getVersion().then((v) => (version = v));
    void refreshHelper().catch(() => {});
    void checkPermissions().catch(() => {});
  });
</script>

<div class="window">
  <div class="drag" data-tauri-drag-region>
    <!-- The toolbar of the Helper tab. -->
    {#if selectedTab.value === HELPER}
      <div class="toolbar-group control-capsule">
        <button onclick={() => void api.openLoginItems()} aria-label={t("Login Items")} title={t("Login Items")}>
          <Symbol name="gear" size={15} />
        </button>
        <button onclick={() => void setHelper("uninstall")} aria-label={t("Unregister Service")} title={t("Unregister Service")}>
          <Symbol name="trash" size={15} />
        </button>
        <button
          onclick={() =>
            void resetBackgroundTasks(
              t("Reset BTM"),
              t("This resets the whole Background Task Management database and will clear your 'Open at Login' and 'App Background Activity' list."),
              t("OK"),
              t("Cancel"),
            )}
          aria-label={t("Reset Background Task Management database")}
          title={t("Reset Background Task Management database")}
        >
          <Symbol name="exclamationmark.triangle" size={15} />
        </button>
      </div>
    {/if}
  </div>
  <nav class="sidebar">
    <ul>
      {#each TABS as tab, index (tab.title)}
        <li>
          <button
            class="item"
            class:selected={selectedTab.value === index}
            aria-pressed={selectedTab.value === index}
            onclick={() => (selectedTab.value = index)}
          >
            <span class="icon"><Symbol name={tab.icon} size={20} /></span>
            <span class="title">{t(tab.title)}</span>
            {#if index === HELPER && !helper.installed}
              <span class="warning" title={t("Please install the helper service")}>
                <Symbol name="exclamationmark.triangle" size={14} />
              </span>
            {/if}
          </button>
        </li>
      {/each}
    </ul>
    <span class="spacer"></span>
    <div class="capsule">
      <button onclick={() => (selectedTab.value = ABOUT)}>{version ? `v${version}`.toUpperCase() : ""}</button>
      <span class="divider"></span>
      <button onclick={() => (showPermissions = !showPermissions)}>{t("Permissions").toUpperCase()}</button>
    </div>
  </nav>
  <main class="detail" class:hide-scrollbars={!scrollIndicators.value}>
    {#if selectedTab.value === 0}
      <GeneralTab />
    {:else if selectedTab.value === 1}
      <InterfaceTab />
    {:else if selectedTab.value === 2}
      <FoldersTab />
    {:else if selectedTab.value === 3}
      <UpdateTab />
    {:else if selectedTab.value === HELPER}
      <HelperTab />
    {:else if selectedTab.value === ABOUT}
      <AboutTab />
    {:else}
      <GeneralTab />
    {/if}
  </main>
  {#if showPermissions}
    <PermissionsSheet onclose={() => (showPermissions = false)} />
  {/if}
</div>

<style>
  .window {
    position: relative;
    display: flex;
    height: 100%;
    background: var(--primary-bg);
  }
  /* The hidden title bar: the window is moved from the top strip. */
  .drag {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    height: var(--titlebar-height);
    z-index: 10;
  }
  .toolbar-group button {
    display: flex;
    align-items: center;
    justify-content: center;
    min-width: 30px;
    height: 28px;
    border-radius: 14px;
    color: var(--primary-text);
  }
  .toolbar-group button:hover {
    background: color-mix(in srgb, var(--primary-text) 10%, transparent);
  }
  .sidebar {
    display: flex;
    flex-direction: column;
    align-items: center;
    flex: none;
    min-width: 180px;
    margin: 8px;
    padding: 0 16px 16px;
    /* The window's buttons sit over the top of the sidebar. */
    padding-top: calc(var(--titlebar-height) - 8px);
    border-radius: 10px;
    background: var(--secondary-bg);
  }
  ul {
    width: 100%;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .item {
    display: flex;
    align-items: center;
    gap: 14px;
    width: 100%;
    padding: 8px 0 8px 8px;
    border-radius: 6px;
    text-align: left;
    white-space: nowrap;
  }
  .item.selected {
    background: color-mix(in srgb, var(--primary-text) 20%, transparent);
  }
  .item .icon {
    display: flex;
    justify-content: center;
    width: 20px;
    color: var(--accent);
  }
  .item .title {
    font-size: 14px;
    color: var(--secondary-text);
  }
  .item.selected .title {
    color: var(--primary-text);
  }
  .warning {
    display: flex;
    color: var(--orange);
  }
  .spacer {
    flex: 1;
  }
  .capsule {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 14px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--primary-text) 8%, transparent);
    white-space: nowrap;
  }
  .capsule button {
    font-size: var(--font-footnote);
    color: var(--secondary-text);
  }
  .capsule .divider {
    width: 1px;
    height: 10px;
    background: color-mix(in srgb, var(--primary-text) 25%, transparent);
  }
  .detail {
    flex: 1;
    min-width: 0;
    overflow-y: auto;
    padding: 16px;
    padding-top: 32px;
  }
  .hide-scrollbars {
    scrollbar-width: none;
  }
</style>
