<!-- One package (PackageRowView of Views/PackageView.swift): its box, name, signature badge,
     identifier, version, files, size, groups, date, location and installer, the Details,
     Forget and Uninstall buttons, and below, once opened, the Bill of Materials: the files of
     the package still there, each with View and Remove. A click on the box opens or closes it. -->
<script lang="ts">
  import Symbol from "../lib/Symbol.svelte";
  import MiddleText from "../lib/MiddleText.svelte";
  import InfoButton from "../files/InfoButton.svelte";
  import { api, type PackageRow } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import { groupName, locationPath, type SortId } from "./packageList";

  let {
    pkg,
    expanded,
    sort,
    files,
    busy,
    sizeText,
    scrollIndicators,
    ontoggle,
    onforget,
    onuninstall,
    onremove,
  }: {
    pkg: PackageRow;
    expanded: boolean;
    sort: SortId;
    /** The files still there; null while they are read. */
    files: string[] | null;
    busy: boolean;
    sizeText: string;
    scrollIndicators: boolean;
    ontoggle: () => void;
    onforget: () => void;
    onuninstall: () => void;
    /** Remove (one file) or Remove All. */
    onremove: (files: string[], all: boolean) => void;
  } = $props();

  // The text of the InfoButton, as in Swift (its key in Localizable.xcstrings).
  const BOM_INFO =
    "By default, pkgutil shows all file paths from the package which might include system paths like /Library/Application Support, /usr/local, etc. and even files that are already deleted from the system.\n\nThis list of BOM files is filtered as follows:\n- Shows directories that are not system directories. \n- Doesn't show files that are duplicated by listing out all contents of parent directories.\n- Doesn't show files that are already deleted.";

  const location = $derived(pkg.installLocation !== "" && pkg.installLocation !== "/" ? locationPath(pkg.installLocation) : "");
  let showReceipts = $state(false);

  /** `.onTapGesture` of the box; the buttons, the disclosure and the file list keep their clicks. */
  function boxClick(event: MouseEvent) {
    const target = event.target as Element | null;
    if (target?.closest("button, summary, .bom-files, .receipts, .info-area")) return;
    if (window.getSelection()?.toString()) return;
    ontoggle();
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions (the Details button opens it from the keyboard) -->
<div class="box" onclick={boxClick}>
  <div class="main">
    <div class="kind-circle">
      <Symbol name="shippingbox.fill" size={14} weight="medium" />
    </div>

    <div class="details">
      <div class="title-line">
        <span class="name">{sort === "id" ? pkg.id : pkg.displayName}</span>
        {#if pkg.isSecure}
          <span
            class="badge green"
            title={t("This package is signed and verified. The package was cryptographically signed by the developer and its integrity has been verified.")}
          >
            <Symbol name="lock.fill" size={9} />
            {t("Secure")}
          </span>
        {:else}
          <span
            class="badge orange"
            title={t("This package is unsigned or unverified. The package was not cryptographically signed, or its signature could not be verified.")}
          >
            <Symbol name="exclamationmark.triangle" size={9} />
            {t("Unsigned")}
          </span>
        {/if}
      </div>

      <div class="lines">
        <span class="caption"><MiddleText text={sort === "id" ? t("Name: %@", pkg.displayName) : t("ID: %@", pkg.id)} /></span>
        <div class="caption inline">
          <span>{t("Version: %@", pkg.version)}</span>
          {#if pkg.fileCount > 0}
            <span>•</span>
            <span class="monospaced-digits">{t("%lld files", pkg.fileCount)}</span>
          {/if}
          {#if pkg.totalSize > 0}
            <span>•</span>
            <span>{sizeText}</span>
          {/if}
        </div>
        {#if pkg.groups.length > 0}
          <div class="groups">
            {#each pkg.groups.slice(0, 3) as group (group)}
              <span class="group">{groupName(group)}</span>
            {/each}
            {#if pkg.groups.length > 3}
              <span class="caption2 secondary">+{pkg.groups.length - 3}</span>
            {/if}
          </div>
        {/if}
        {#if pkg.installDateText !== ""}
          <div class="caption inline">
            <span>{t("Installed:")}</span>
            <span>{pkg.installDateText}</span>
          </div>
        {/if}
        {#if location !== ""}
          <div class="caption inline">
            <span class="label">{t("Location:")}</span>
            <MiddleText text={location} />
          </div>
        {/if}
        {#if pkg.installProcessName !== ""}
          <div class="caption inline">
            <span>{t("Installer:")}</span>
            <span>{pkg.installProcessName}</span>
          </div>
        {/if}
      </div>
    </div>

    <div class="buttons">
      <button class="blue" disabled={busy} title={expanded ? t("Hide details") : t("Show file details")} onclick={ontoggle}>
        {expanded ? t("Close") : t("Details")}
      </button>
      <span class="separator"></span>
      <button class="orange" disabled={busy} title={t("Remove package from system records (does not delete files)")} onclick={onforget}>
        {t("Forget")}
      </button>
      <span class="separator"></span>
      <button class="red" disabled={busy} title={t("Completely remove package: delete all files, receipts, and forget package")} onclick={onuninstall}>
        {t("Uninstall")}
      </button>
      {#if busy}
        <span class="spinner" role="progressbar"></span>
      {/if}
    </div>
  </div>

  {#if expanded}
    <div class="divider"></div>
    <div class="expanded">
      <div class="bom-header">
        <span class="info-area"><InfoButton text={t(BOM_INFO)} /></span>
        <span class="headline">{t("Bill of Materials")}</span>
        {#if files !== null}
          <span class="caption2 secondary monospaced-digits">{t("%lld valid files found", files.length)}</span>
          <span class="spacer"></span>
          {#if files.length > 1}
            <button class="red small" disabled={busy} title={t("Delete all remaining package files")} onclick={() => onremove(files ?? [], true)}>
              {t("Remove All")}
            </button>
          {/if}
        {/if}
      </div>

      {#if pkg.additionalInfo !== ""}
        <div class="additional">
          <span class="caption strong">{t("Additional Info:")}</span>
          <span class="caption secondary">{pkg.additionalInfo}</span>
        </div>
      {/if}

      <div class="receipt-lines">
        <div class="caption inline">
          <span class="label secondary">{t("Receipt Path:")}</span>
          <span class="primary"><MiddleText text={pkg.receiptPath} /></span>
        </div>
        {#if pkg.installLocation !== ""}
          <div class="caption inline">
            <span class="label secondary">{t("Install Location:")}</span>
            <span class="primary"><MiddleText text={locationPath(pkg.installLocation)} /></span>
          </div>
        {/if}
      </div>

      {#if pkg.receiptPaths.length > 1}
        <details class="receipts" bind:open={showReceipts}>
          <summary class="caption secondary">{t("Receipt Storage Paths (%lld)", pkg.receiptPaths.length)}</summary>
          <div class="receipt-paths">
            {#each pkg.receiptPaths as path (path)}
              <span class="caption2 secondary">{path}</span>
            {/each}
          </div>
        </details>
      {/if}

      {#if files === null}
        <div class="loading caption secondary">
          <span class="spinner" role="progressbar"></span>
          {t("Loading files...")}
        </div>
      {:else if files.length === 0}
        <p class="all-removed caption2 secondary">
          {t("All valid package files from the BOM list have been removed. You may Forget this package.")}
        </p>
      {:else}
        <div class={["bom-files", { "no-indicators": !scrollIndicators }]}>
          {#each files as file, index (file)}
            <div class={["bom-file", { odd: index % 2 === 1 }]}>
              <span class="secondary"><Symbol name="doc.text" size={10} /></span>
              <span class="caption file-path"><MiddleText text={file} /></span>
              <button class="blue small" title={t("Show file in Finder")} onclick={() => void api.revealInFinder(file)}>{t("View")}</button>
              <span class="separator"></span>
              <button class="red small" disabled={busy} title={t("Delete this file")} onclick={() => onremove([file], false)}>{t("Remove")}</button>
            </div>
          {/each}
        </div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .box {
    border-radius: 8px;
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    background: var(--secondary-bg);
    transition: background 0.2s var(--ease);
  }
  .box:hover {
    background: color-mix(in srgb, var(--secondary-bg) 80%, transparent);
  }
  .main {
    display: flex;
    align-items: flex-start;
    gap: 12px;
  }
  .kind-circle {
    flex: none;
    width: 32px;
    height: 32px;
    border-radius: 50%;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--green);
    background: color-mix(in srgb, var(--green) 20%, transparent);
  }
  .details {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .title-line {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
  .name {
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .badge {
    flex: none;
    display: flex;
    align-items: center;
    gap: 2px;
    font-size: 10px;
  }
  .lines {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }
  .caption {
    font-size: var(--font-caption);
    color: var(--secondary-text);
    min-width: 0;
  }
  .caption2 {
    font-size: 10px;
  }
  .inline {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .label {
    flex: none;
  }
  .groups {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .group {
    font-size: 10px;
    padding: 2px 6px;
    border-radius: 4px;
    color: var(--blue);
    background: color-mix(in srgb, var(--blue) 20%, transparent);
  }
  .buttons {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .buttons button,
  button.small {
    font-size: var(--font-callout);
  }
  button.small {
    font-size: var(--font-caption);
  }
  button:disabled {
    opacity: 0.5;
  }
  .separator {
    flex: none;
    width: 1px;
    height: 10px;
    background: color-mix(in srgb, var(--primary-text) 20%, transparent);
  }
  .blue {
    color: var(--blue);
  }
  .red {
    color: var(--red);
  }
  .orange {
    color: var(--orange);
  }
  .green {
    color: var(--green);
  }
  .secondary {
    color: var(--secondary-text);
  }
  .primary {
    color: var(--primary-text);
    min-width: 0;
  }
  .strong {
    font-weight: 600;
    color: var(--primary-text);
  }
  .divider {
    height: 1px;
    background: color-mix(in srgb, var(--primary-text) 10%, transparent);
  }
  .expanded {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .bom-header {
    display: flex;
    align-items: center;
  }
  .headline {
    font-weight: 600;
    padding: 0 5px;
  }
  .spacer {
    flex: 1;
  }
  .additional {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 8px;
    border-radius: 6px;
    background: color-mix(in srgb, var(--secondary-bg) 30%, transparent);
  }
  .receipt-lines {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .receipts {
    padding-bottom: 8px;
  }
  .receipts summary {
    cursor: default;
  }
  .receipt-paths {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 4px 0 0 8px;
    -webkit-user-select: text;
    user-select: text;
  }
  .loading {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 40px;
  }
  .all-removed {
    margin: 0;
    padding: 0 8px;
    min-height: 60px;
    opacity: 0.8;
  }
  .bom-files {
    max-height: 200px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 4px;
    border-radius: 6px;
    background: color-mix(in srgb, var(--secondary-bg) 50%, transparent);
  }
  .bom-files.no-indicators {
    scrollbar-width: none;
  }
  .bom-files.no-indicators::-webkit-scrollbar {
    display: none;
  }
  .bom-file {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 2px 0;
  }
  .bom-file.odd {
    background: color-mix(in srgb, var(--secondary-text) 5%, transparent);
  }
  .file-path {
    flex: 1;
    color: var(--primary-text);
  }
  .spinner {
    width: 10px;
    height: 10px;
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
