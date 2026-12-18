<!-- One service of the Services page (port of LaunchItemRowView of Views/DaemonView.swift): its
     kind and state, its label and badges, its status, why it is an orphan, its files, and the
     Start/Stop/Restart/Remove buttons. -->
<script lang="ts">
  import Symbol from "../lib/Symbol.svelte";
  import MiddleText from "../lib/MiddleText.svelte";
  import { api, type ServiceRow } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import { KINDS, orphanText, statusColor, statusText } from "./serviceList";

  let {
    row,
    busy,
    onaction,
    onremove,
  }: {
    row: ServiceRow;
    busy: boolean;
    onaction: (action: "load" | "unload" | "kickstart" | "remove") => void;
    onremove: () => void;
  } = $props();

  const kind = $derived(KINDS[row.kind]);
  const loaded = $derived(row.status !== "Not Loaded");
  const color = $derived(statusColor(row));
  const runtimeOnly = $derived(row.path === "Runtime Only");
  const removeHelp = $derived(
    row.orphanReason
      ? t("Stop the orphaned service and move its property list to the Trash")
      : row.removablePlist
        ? t("Stop the service and move its property list to the Trash")
        : t("Remove the service registration"),
  );

  function remove() {
    if (row.orphanReason || row.removablePlist) onremove();
    else onaction("remove");
  }

  function reveal() {
    if (row.bundlePath) void api.openPath(row.bundlePath);
    else void api.revealInFinder(row.path);
  }
</script>

<div class="row" role="listitem">
  <div class="indicators">
    <div class="kind-circle" style:--kind={kind.color}>
      <Symbol name={kind.icon} size={14} weight="medium" />
    </div>
    <span class="status-dot" style:background={color}></span>
  </div>

  <div class="content">
    <div class="title-line">
      <span class="label">{row.label}</span>
      <span class="badge" style:--badge={kind.color}>{t(kind.title)}</span>
      {#if row.orphanReason}
        <!-- Its own key: "Orphaned" is the filter, plural in several languages. -->
        <span class="badge" style:--badge="var(--orange)" title={orphanText(row.orphanReason)}>{t("Orphan")}</span>
      {/if}
    </div>

    <div class="status-line">
      <span class="secondary">{t("Status:")}</span>
      <span style:color={color}>{statusText(row)}</span>
      {#if row.pid}
        <span class="secondary">•</span>
        <span class="secondary">{t("PID: %@", row.pid)}</span>
      {/if}
    </div>

    {#if row.orphanReason}
      <div class="orphan-line">
        <Symbol name="exclamationmark.triangle.fill" size={10} />
        <span class="reason">{orphanText(row.orphanReason)}</span>
      </div>
    {/if}

    {#if row.path !== ""}
      <div class="path-line">
        {#if !runtimeOnly}
          <!-- The Swift app also showed this button for a service with no file, where it did nothing. -->
          <button class="folder" onclick={reveal} title={t("Open in Finder")} aria-label={t("Open in Finder")}>
            <Symbol name="folder" size={13} />
          </button>
        {/if}
        <div class="paths">
          {#if row.bundlePath}
            <MiddleText text={t("Bundle: %@", row.bundlePath)} />
          {/if}
          <MiddleText text={t("Plist: %@", row.path)} />
          {#each row.embeddedPlistPaths as embedded (embedded)}
            <div class="embedded">
              <Symbol name="doc.badge.plus" size={9} />
              <MiddleText text={t("Also in: %@", embedded)} />
            </div>
          {/each}
        </div>
      </div>
    {/if}
  </div>

  <div class="actions">
    <div class="buttons">
      {#if loaded}
        <button class="orange" disabled={busy} title={t("Unload the service")} onclick={() => onaction("unload")}>{t("Stop")}</button>
        <button class="blue" disabled={busy} title={t("Restart the service")} onclick={() => onaction("kickstart")}>{t("Restart")}</button>
      {:else}
        <button class="green" disabled={busy} title={t("Load the service")} onclick={() => onaction("load")}>{t("Start")}</button>
      {/if}
      <button class="red" disabled={busy} title={removeHelp} onclick={remove}>{t("Remove")}</button>
    </div>
    {#if busy}
      <span class="spinner" role="progressbar"></span>
    {/if}
  </div>
</div>

<style>
  .row {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    padding: 16px;
    border-radius: 8px;
    background: var(--secondary-bg);
  }
  .indicators {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
  }
  .kind-circle {
    width: 32px;
    height: 32px;
    border-radius: 50%;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--kind);
    background: color-mix(in srgb, var(--kind) 20%, transparent);
  }
  .status-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
  }
  .content {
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
  .label {
    font-size: var(--font-body);
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .badge {
    flex: none;
    padding: 2px 6px;
    border-radius: 4px;
    font-size: var(--font-caption);
    color: var(--badge);
    background: color-mix(in srgb, var(--badge) 20%, transparent);
  }
  .status-line {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: var(--font-caption);
  }
  .secondary {
    color: var(--secondary-text);
  }
  .orphan-line {
    display: flex;
    align-items: flex-start;
    gap: 4px;
    font-size: var(--font-caption);
    color: var(--orange);
  }
  .reason {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
    overflow-wrap: anywhere;
  }
  .path-line {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
  .folder {
    display: flex;
    color: var(--accent);
  }
  .paths {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: var(--font-caption);
    color: var(--secondary-text);
  }
  .embedded {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    font-size: var(--font-caption2);
    color: var(--orange);
  }
  .actions {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
  }
  .buttons {
    display: flex;
    gap: 6px;
  }
  .buttons button {
    font-size: var(--font-callout);
  }
  .buttons button:disabled {
    opacity: 0.5;
  }
  .orange {
    color: var(--orange);
  }
  .blue {
    color: var(--blue);
  }
  .green {
    color: var(--green);
  }
  .red {
    color: var(--red);
  }
  .spinner {
    width: 11px;
    height: 11px;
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
