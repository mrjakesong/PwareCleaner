<!-- The sections of the app list: User, System, macOS (port of Views/AppsView/AppsListView.swift). -->
<script lang="ts">
  import { t } from "../lib/i18n.svelte";
  import { getPref } from "../lib/prefs.svelte";
  import type { AppRow } from "../lib/api";
  import SectionHeader from "./SectionHeader.svelte";
  import AppListItem from "./AppListItem.svelte";
  import GridAppItem from "./GridAppItem.svelte";

  let { apps, grid }: { apps: AppRow[]; grid: boolean } = $props();

  const sections = $derived(
    [
      { title: t("User"), apps: apps.filter((a) => !a.system && a.protection !== "macOS") },
      { title: t("System"), apps: apps.filter((a) => a.system && a.protection !== "macOS") },
      { title: "macOS", apps: apps.filter((a) => a.protection === "macOS") },
    ].filter((s) => s.apps.length > 0),
  );
  const columns = $derived(Math.min(5, Math.max(1, ...sections.map((s) => s.apps.length))));
  let collapsed = $state<Record<string, boolean>>({});
</script>

<div class={["scroll", { "hide-indicators": !getPref("settings.interface.scrollIndicators") }]}>
  {#each sections as section, index (section.title)}
    <div class={["section", { grid, spaced: !grid && index > 0 }]}>
      <SectionHeader title={section.title} count={section.apps.length} ontoggle={() => (collapsed[section.title] = !collapsed[section.title])} />
      {#if !collapsed[section.title]}
        {#if grid}
          {const max = $derived(Math.min(columns, section.apps.length))}
          <div class="grid-items" style:max-width="{max * 120 + (max - 1) * 5 + 10}px">
            {#each section.apps as app (app.path)}
              <GridAppItem {app} />
            {/each}
          </div>
        {:else}
          {#each section.apps as app (app.path)}
            <AppListItem {app} />
          {/each}
        {/if}
      {/if}
    </div>
  {/each}
</div>

<style>
  .scroll {
    height: 100%;
    overflow-y: auto;
  }
  .hide-indicators {
    scrollbar-width: none;
  }
  .hide-indicators::-webkit-scrollbar {
    display: none;
  }
  .section.grid {
    display: flex;
    flex-direction: column;
    gap: 5px;
    padding: 0 5px;
    margin-bottom: 10px;
  }
  .spaced {
    margin-top: 5px;
  }
  .grid-items {
    display: grid;
    grid-template-columns: repeat(auto-fill, 120px);
    gap: 5px;
  }
</style>
