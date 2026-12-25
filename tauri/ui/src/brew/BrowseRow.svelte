<!-- A package of the Browse section (SearchResultRowView of Views/Brew/SearchInstallSection.swift):
     the app's icon for an installed cask, else a symbol; the name and version (installed →
     available when outdated), the description; the size of an installed package; Install,
     Update or Uninstall; the tap of a package of another tap, Pin for an installed formula, and
     Details. -->
<script lang="ts">
  import Symbol from "../lib/Symbol.svelte";
  import { iconURL } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import { brew, infoKey, install, installedPackage, outdatedVersions, togglePin, uninstall, update } from "./brewState.svelte";
  import { isOfficialTap, stripRevision, type BrowseRow } from "./browseList";

  let { row, sizeText, oninfo }: { row: BrowseRow; sizeText: string | null; oninfo: () => void } = $props();

  const installed = $derived(installedPackage(row.name, row.isCask));
  const versions = $derived(installed ? outdatedVersions(row.name, row.isCask) : undefined);
  const pinned = $derived(!row.isCask && (installed?.isPinned ?? false));
  const busy = $derived(brew.busy[infoKey(row.name, row.isCask)]);
  const appPath = $derived(installed ? (brew.info[infoKey(installed.name, true)]?.appPath ?? null) : null);
  const label = $derived(row.displayName ?? row.name);
  const shownVersion = $derived(row.version ? stripRevision(row.version) : null);
</script>

<div class="row">
  {#if row.isCask && appPath}
    <img class="app-icon" src={iconURL(appPath, 40)} alt="" width="40" height="40" draggable="false" />
  {:else}
    <span class={["icon", { cask: row.isCask }]}>
      <Symbol name={row.isCask ? "macwindow" : "terminal"} size={18} weight="medium" />
    </span>
  {/if}

  <div class="text">
    <div class="title">
      <span class="headline">{label}</span>
      {#if versions}
        <span class="footnote"
          >(<span class="orange">{versions.installed}</span> → <span class="green">{versions.available}</span>)</span
        >
      {:else if shownVersion}
        <span class={["footnote", { faint: !installed }]}>({shownVersion})</span>
      {/if}
    </div>
    {#if row.description}
      <span class="caption description">{row.description}</span>
    {/if}
  </div>

  <span class="spacer"></span>

  {#if installed}
    <span class="caption size">{sizeText ?? t("Calculating...")}</span>
  {/if}

  {#if busy}
    <span class="caption busy"
      ><span class="spinner" role="progressbar"></span>{busy === "installing" ? t("Installing...") : t("Uninstalling...")}</span
    >
  {:else if versions}
    <button class="action orange" onclick={() => void update(row.name, row.isCask, label)}>
      {pinned ? t("Update (Pinned)") : t("Update")}
    </button>
    <button class="action red" onclick={() => void uninstall(row.name, row.isCask, label)}>{t("Uninstall")}</button>
  {:else if installed}
    <button class="action red" onclick={() => void uninstall(row.name, row.isCask, label)}>{t("Uninstall")}</button>
  {:else}
    <button class="action accent" onclick={() => void install(row.name, row.isCask, label)}>{t("Install")}</button>
  {/if}

  {#if row.tap && !isOfficialTap(row.tap)}
    <span class="secondary" title={t("Installed from tap: %@", row.tap)}><Symbol name="spigot" size={14} /></span>
  {/if}
  {#if installed && !row.isCask}
    <button
      class={pinned ? "orange" : "secondary"}
      title={pinned ? t("Unpin version") : t("Pin version")}
      aria-label={pinned ? t("Unpin version") : t("Pin version")}
      onclick={() => void togglePin(installed)}
    >
      <Symbol name={pinned ? "pin.fill" : "pin"} size={14} />
    </button>
  {/if}
  {#if isOfficialTap(row.tap)}
    <button class="accent" title={t("Details")} aria-label={t("Details")} onclick={oninfo}>
      <Symbol name="info.circle" size={16} />
    </button>
  {/if}
</div>

<style>
  .row {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 16px;
    border-radius: 8px;
    background: var(--secondary-bg);
    transition: background 0.2s var(--ease);
  }
  .row:hover {
    background: color-mix(in srgb, var(--secondary-bg) 80%, transparent);
  }
  .app-icon {
    flex: none;
    width: 40px;
    height: 40px;
  }
  .icon {
    flex: none;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 40px;
    height: 40px;
    border-radius: 50%;
    color: var(--green);
    background: color-mix(in srgb, var(--green) 20%, transparent);
  }
  .icon.cask {
    color: var(--purple);
    background: color-mix(in srgb, var(--purple) 20%, transparent);
  }
  .text {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .title {
    display: flex;
    align-items: baseline;
    gap: 4px;
    min-width: 0;
  }
  .headline {
    font-weight: 600;
  }
  .footnote {
    font-size: var(--font-footnote);
    color: var(--secondary-text);
    white-space: nowrap;
  }
  .faint {
    opacity: 0.8;
  }
  .caption {
    font-size: var(--font-caption);
    color: var(--secondary-text);
  }
  .description {
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .spacer {
    flex: 1;
  }
  .size,
  .busy {
    flex: none;
    white-space: nowrap;
  }
  .busy {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .action {
    flex: none;
    white-space: nowrap;
  }
  button,
  .secondary {
    display: flex;
    flex: none;
  }
  .accent {
    color: var(--accent);
  }
  .orange {
    color: var(--orange);
  }
  .green {
    color: var(--green);
  }
  .red {
    color: var(--red);
  }
  .secondary {
    color: var(--secondary-text);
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
