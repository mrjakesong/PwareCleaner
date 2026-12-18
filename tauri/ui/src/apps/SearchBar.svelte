<!-- The search field of the app list, with its options menu (port of SearchBarSidebar and
     SimpleSearchStyleSidebar in Style/Styles.swift). -->
<script lang="ts">
  import Symbol from "../lib/Symbol.svelte";
  import { t } from "../lib/i18n.svelte";
  import { popupBelow } from "../lib/menu";
  import { pref } from "../lib/prefs.svelte";
  import { appState, loadApps } from "../state.svelte";
  import { SORT_OPTIONS } from "./sorting";

  let { search = $bindable("") }: { search: string } = $props();

  const sort = pref("settings.general.selectedSortAppsList");
  const sidebarWidth = pref("settings.general.sidebarWidth");
  const multiSelect = pref("settings.interface.multiSelect");
  let menuButton: HTMLButtonElement | undefined = $state();
  let field: HTMLInputElement | undefined = $state();

  $effect(() => field?.focus());

  function showOptions() {
    if (!menuButton) return;
    popupBelow(menuButton, [
      { header: t("Sorting") },
      ...SORT_OPTIONS.map((o) => ({ text: t(o.title), checked: sort.value === o.id, action: () => (sort.value = o.id) })),
      { separator: true },
      { header: t("Layout") },
      { text: t("List View"), checked: sidebarWidth.value < 316, action: () => (sidebarWidth.value = 265) },
      { text: t("Grid View"), checked: sidebarWidth.value > 316, action: () => (sidebarWidth.value = 375) },
      { separator: true },
      { header: t("Options") },
      { text: t("Refresh List"), action: () => void loadApps() },
      {
        text: multiSelect.value ? t("Hide multi-select") : t("Show multi-select"),
        action: () => {
          multiSelect.value = !multiSelect.value;
          if (!multiSelect.value) {
            appState.externalPaths = [];
            appState.multiMode = false;
          }
        },
      },
    ]);
  }
</script>

<div class="bar">
  <input bind:this={field} bind:value={search} placeholder={t("Search...")} spellcheck="false" aria-label={t("Search...")} />
  {#if search !== ""}
    <button class="icon" onclick={() => (search = "")} aria-label={t("Clear text")} title={t("Clear text")}>
      <Symbol name="delete.left.fill" size={13} />
    </button>
  {/if}
  <button bind:this={menuButton} class="icon menu" onclick={showOptions} aria-label={t("Options")} title={t("Options")}>
    <Symbol name="line.3.horizontal" size={13} />
  </button>
</div>

<style>
  /* controlGroup(Capsule, level: .primary): thin material, a dark rim and a soft shadow. */
  .bar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 14px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--primary-bg) 45%, transparent);
    backdrop-filter: blur(20px) saturate(1.5);
    box-shadow:
      0 0 1px rgb(0 0 0 / 0.8),
      0 0 10px rgb(0 0 0 / 0.1);
  }
  :global(:root[data-scheme="dark"]) .bar {
    box-shadow:
      0 0 1px rgb(0 0 0 / 0.5),
      0 0 8px rgb(0 0 0 / 0.2),
      inset 0 1px 0 rgb(255 255 255 / 0.06);
  }
  input {
    flex: 1;
    min-width: 0;
    border: none;
    outline: none;
    background: transparent;
    font-size: var(--font-title3);
    caret-color: color-mix(in srgb, var(--primary-text) 20%, transparent);
    -webkit-user-select: text;
    user-select: text;
  }
  input::placeholder {
    color: var(--secondary-text);
  }
  .icon {
    display: flex;
    align-items: center;
    color: var(--secondary-text);
    padding: 2px;
  }
  .menu {
    width: 16px;
    justify-content: center;
  }
</style>
