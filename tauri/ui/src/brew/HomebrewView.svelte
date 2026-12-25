<!-- The Homebrew page (port of Views/Brew/HomebrewView.swift): "Homebrew Not Installed" with a
     link to brew.sh, or the sections Browse, Taps, Auto Update and Maintenance in a segmented
     control, with Refresh (Stop while a brew command runs) in the toolbar. -->
<script lang="ts">
  import ConsoleButton from "../lib/ConsoleButton.svelte";
  import { onMount, untrack } from "svelte";
  import Symbol from "../lib/Symbol.svelte";
  import { api } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import { appState, loadApps } from "../state.svelte";
  import { brew, loadAvailable, loadInstalled, loadStatus, loadTaps } from "./brewState.svelte";
  import BrowseSection from "./BrowseSection.svelte";
  import TapsSection from "./TapsSection.svelte";
  import MaintenanceSection from "./MaintenanceSection.svelte";
  import AutoUpdateSection from "./AutoUpdateSection.svelte";

  type Section = "browse" | "taps" | "autoUpdate" | "maintenance";
  const SECTIONS: { id: Section; title: string; icon: string; refreshHelp: string }[] = [
    { id: "browse", title: "Browse", icon: "magnifyingglass", refreshHelp: "Refresh the packages" },
    { id: "taps", title: "Taps", icon: "point.3.filled.connected.trianglepath.dotted", refreshHelp: "Refresh the taps" },
    {
      id: "autoUpdate",
      title: "Auto Update",
      icon: "clock.arrow.2.circlepath",
      refreshHelp: "Refresh the automatic updates",
    },
    {
      id: "maintenance",
      title: "Maintenance",
      icon: "wrench.and.screwdriver.fill",
      refreshHelp: "Refresh the maintenance data",
    },
  ];

  let section = $state<Section>("browse");
  const current = $derived(SECTIONS.find((s) => s.id === section) ?? SECTIONS[0]!);

  onMount(() => {
    void loadStatus().then(() => {
      if (brew.installed) {
        void loadTaps();
        void loadInstalled();
      }
    });
  });

  /** Refresh of the toolbar, or Tools › Refresh (`HomebrewViewShouldRefresh`). */
  function refresh() {
    if (!brew.installed) {
      void loadStatus();
      return;
    }
    if (section === "browse") {
      // After `brew update`, as in Swift; the app list too, for the casks' apps.
      void loadInstalled();
      void loadAvailable(true);
      void loadApps();
    } else if (section === "taps") {
      void loadTaps();
    } else if (section === "autoUpdate") {
      brew.autoUpdateRefresh++;
    } else if (section === "maintenance") {
      void loadInstalled();
      void loadTaps();
      brew.maintenanceRefresh++;
    }
  }

  const refreshAtMount = untrack(() => appState.refresh.homebrew);
  $effect(() => {
    if (appState.refresh.homebrew !== refreshAtMount) untrack(refresh);
  });
</script>

{#if brew.installed}
  <div class="toolbar-group control-capsule">
    <ConsoleButton />
    {#if brew.running}
      <button title={t("Cancel running Homebrew operation")} aria-label={t("Stop")} onclick={() => void api.brewCancel()}>
        <Symbol name="stop.circle" size={14} />
      </button>
    {:else}
      <button title={t(current.refreshHelp)} aria-label={t("Refresh")} onclick={refresh}>
        <Symbol name="arrow.counterclockwise" size={14} />
      </button>
    {/if}
  </div>
{/if}

<div class="view">
  {#if brew.installed === false}
    <div class="not-installed">
      <span class="secondary"><Symbol name="exclamationmark.triangle" size={60} /></span>
      <h1>{t("Homebrew Not Installed")}</h1>
      <p>{t("Homebrew is not installed on your system. This feature requires Homebrew to manage packages.")}</p>
      <button class="prominent" onclick={() => void api.openPath("https://brew.sh")}>{t("Install Homebrew")}</button>
    </div>
  {:else if brew.installed}
    <div class="picker">
      <div class="segmented" role="tablist">
        {#each SECTIONS as item (item.id)}
          <button
            role="tab"
            aria-selected={section === item.id}
            class={{ selected: section === item.id }}
            onclick={() => (section = item.id)}
          >
            <Symbol name={item.icon} size={12} />
            {t(item.title)}
          </button>
        {/each}
      </div>
    </div>
    <div class="section">
      {#if section === "browse"}
        <BrowseSection />
      {:else if section === "taps"}
        <TapsSection />
      {:else if section === "autoUpdate"}
        <AutoUpdateSection />
      {:else if section === "maintenance"}
        <MaintenanceSection />
      {/if}
    </div>
  {/if}
</div>

<style>
  .toolbar-group button {
    display: flex;
    align-items: center;
    justify-content: center;
    min-width: 30px;
    height: 28px;
    border-radius: 14px;
  }
  .toolbar-group button:hover {
    background: color-mix(in srgb, var(--primary-text) 10%, transparent);
  }
  .view {
    height: 100%;
    display: flex;
    flex-direction: column;
    padding-top: 52px;
  }
  .not-installed {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 20px;
    padding: 0 40px;
    text-align: center;
  }
  .not-installed h1 {
    margin: 0;
    font-size: var(--font-title);
    font-weight: 700;
  }
  .not-installed p {
    margin: 0;
    font-size: var(--font-callout);
    color: var(--secondary-text);
  }
  .secondary {
    display: flex;
    color: var(--secondary-text);
  }
  .prominent {
    padding: 4px 14px;
    border-radius: 6px;
    font-size: var(--font-callout);
    color: white;
    background: var(--accent);
  }
  .picker {
    display: flex;
    justify-content: center;
    padding: 10px 20px 5px;
  }
  /* pickerStyle(.segmented) */
  .segmented {
    display: flex;
    padding: 2px;
    gap: 2px;
    border-radius: 7px;
    background: color-mix(in srgb, var(--primary-text) 8%, transparent);
  }
  .segmented button {
    display: flex;
    align-items: center;
    gap: 5px;
    padding: 3px 12px;
    border-radius: 5px;
  }
  .segmented button.selected {
    background: var(--primary-bg);
    box-shadow: 0 1px 2px rgb(0 0 0 / 0.2);
  }
  .segmented button:disabled {
    opacity: 0.4;
  }
  .section {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
</style>
