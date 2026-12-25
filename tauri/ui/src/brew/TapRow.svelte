<!-- A tap (TapRowView of Views/Brew/TapManagementSection.swift): its icon, name, Official or
     Third-party, its folder, See Packages (the formulae and casks of the tap, which can be
     installed or uninstalled) and Remove (`brew untap --force`: what it installed stays). -->
<script lang="ts">
  import Symbol from "../lib/Symbol.svelte";
  import { api, type BrewTap } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import { brew, brewErrorText } from "./brewState.svelte";
  import TapPackageRow from "./TapPackageRow.svelte";

  let { tap }: { tap: BrewTap } = $props();

  let expanded = $state(false);
  let removing = $state(false);
  let loadingPackages = $state(false);
  let formulae = $state<string[]>([]);
  let casks = $state<string[]>([]);

  async function toggle() {
    expanded = !expanded;
    if (!expanded) return;
    loadingPackages = true;
    try {
      const found = await api.brewTapPackages(tap.name);
      formulae = found.formulae;
      casks = found.casks;
    } catch (error) {
      await api.showAlert("critical", t("Error"), brewErrorText(error), [t("Okay")]);
      formulae = [];
      casks = [];
    } finally {
      loadingPackages = false;
    }
  }

  async function remove() {
    const answer = await api.showAlert("warning", t("Remove %@?", tap.name), t("Are you sure you want to remove this tap?"), [
      t("Remove"),
      t("Cancel"),
    ]);
    if (answer !== 0) return;
    removing = true;
    try {
      // The packages of the tap stay installed: only the row goes.
      await api.brewRemoveTap(tap.name);
      brew.taps = brew.taps.filter((other) => other.name !== tap.name);
    } catch (error) {
      await api.showAlert("critical", t("Error"), brewErrorText(error), [t("Okay")]);
    } finally {
      removing = false;
    }
  }
</script>

<div class="row">
  <div class="main">
    <span class={["icon", { official: tap.isOfficial }]}>
      <Symbol name={tap.isOfficial ? "mug" : "point.3.filled.connected.trianglepath.dotted"} size={18} weight="medium" />
    </span>
    <div class="details">
      <span class="headline">{tap.name}</span>
      <div class="line caption">
        {#if tap.isOfficial}
          <span class="blue"><Symbol name="checkmark.seal.fill" size={10} /> {t("Official")}</span>
        {:else}
          <span>{t("Third-party")}</span>
        {/if}
        <span>•</span>
        <span class="path">{tap.path}</span>
      </div>
    </div>
    <span class="spacer"></span>
    <button class="borderless accent" title={t("View packages in this tap")} onclick={() => void toggle()}>
      <Symbol name={expanded ? "chevron.up" : "chevron.down"} size={11} />
      {expanded ? t("Hide Packages") : t("See Packages")}
    </button>
    {#if removing}
      <span class="caption busy"><span class="spinner small" role="progressbar"></span>{t("Removing...")}</span>
    {:else}
      <button class="borderless red" title={t("Remove tap")} onclick={() => void remove()}>
        <Symbol name="trash" size={11} />
        {t("Remove")}
      </button>
    {/if}
  </div>

  {#if expanded}
    <div class="packages">
      <div class="divider"></div>
      {#if loadingPackages}
        <span class="caption centered"><span class="spinner small" role="progressbar"></span>{t("Loading packages...")}</span>
      {:else if formulae.length === 0 && casks.length === 0}
        <span class="caption centered">{t("No packages found in this tap")}</span>
      {:else}
        {#if formulae.length > 0}
          <span class="caption strong">{t("Formulae (%lld)", formulae.length)}</span>
          {#each formulae as name (name)}
            <TapPackageRow tapName={tap.name} packageName={name} isCask={false} />
          {/each}
        {/if}
        {#if casks.length > 0}
          <span class={["caption strong", { after: formulae.length > 0 }]}>{t("Casks (%lld)", casks.length)}</span>
          {#each casks as name (name)}
            <TapPackageRow tapName={tap.name} packageName={name} isCask={true} />
          {/each}
        {/if}
      {/if}
    </div>
  {/if}
</div>

<style>
  .row {
    flex: none;
    border-radius: 8px;
    background: var(--secondary-bg);
    transition: background 0.2s var(--ease);
  }
  .row:hover {
    background: color-mix(in srgb, var(--secondary-bg) 80%, transparent);
  }
  .main {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 16px;
  }
  .icon {
    flex: none;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 40px;
    height: 40px;
    border-radius: 50%;
    color: var(--orange);
    background: color-mix(in srgb, var(--orange) 20%, transparent);
  }
  .icon.official {
    color: var(--blue);
    background: color-mix(in srgb, var(--blue) 20%, transparent);
  }
  .details {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .headline {
    font-weight: 600;
  }
  .line {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }
  .path {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .caption {
    font-size: var(--font-caption);
    color: var(--secondary-text);
  }
  .strong {
    font-weight: 600;
    padding: 0 16px;
  }
  .strong.after {
    padding-top: 8px;
  }
  .blue {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    color: var(--blue);
  }
  .spacer {
    flex: 1;
  }
  .borderless {
    flex: none;
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .accent {
    color: var(--accent);
  }
  .red {
    color: var(--red);
  }
  .busy,
  .centered {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .centered {
    justify-content: center;
    padding: 8px 0;
  }
  .packages {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 0 16px 8px;
  }
  .divider {
    height: 1px;
    margin: 0 16px 4px;
    background: color-mix(in srgb, var(--primary-text) 10%, transparent);
  }
  .spinner {
    width: 13px;
    height: 13px;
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
