<!-- One plug-in (PluginRowView and AudioPluginRowView of Views/PluginsView.swift): its box, its
     symbol, name, path, category and size, View and Delete; for an audio plug-in, the search
     of related files below the row, whose ticked files Delete removes with it. -->
<script lang="ts">
  import { onDestroy, untrack } from "svelte";
  import Symbol from "../lib/Symbol.svelte";
  import CircleCheckbox from "../lib/CircleCheckbox.svelte";
  import MiddleText from "../lib/MiddleText.svelte";
  import { api, type PluginRow, type RelatedFile } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import { confirmedRemoval } from "../lib/removal";
  import { updateUndoItems } from "../appMenu";
  import { rowLook } from "./pluginList";

  let {
    plugin,
    selected,
    sizeText,
    formatSize,
    ontoggle,
    onrelated,
    onremove,
    onremoved,
  }: {
    plugin: PluginRow;
    selected: boolean;
    sizeText: string;
    formatSize: (size: number) => string;
    ontoggle: () => void;
    /** The related files ticked, which go with the plug-in when the page removes it. */
    onrelated: (files: string[]) => void;
    /** Delete without related files: the page removes the plug-in. */
    onremove: () => void;
    /** The plug-in and related files were removed here: the page reads the list again. */
    onremoved: () => void;
  } = $props();

  const look = $derived(rowLook(plugin.category));
  const audio = $derived(plugin.category === "Audio");

  let expanded = $state(false);
  let searching = $state(false);
  let related = $state<RelatedFile[]>([]);
  let relatedSelected = $state(new Set<string>());
  let busy = $state(false);
  /** The search running; an earlier one that ends late is ignored. */
  let searchRun = 0;

  // The page is told of the related files ticked while they are shown: its "Delete N Selected"
  // left them in place, ticked or not.
  $effect(() => {
    const files = expanded ? related.filter((f) => relatedSelected.has(f.path)).map((f) => f.path) : [];
    untrack(() => onrelated(files));
  });
  onDestroy(() => onrelated([]));

  async function search() {
    const run = ++searchRun;
    searching = true;
    related = [];
    relatedSelected = new Set();
    try {
      const found = await api.pluginRelatedFiles(plugin.path, plugin.name, plugin.isDirectory);
      if (run !== searchRun) return;
      related = found;
      // Ticked with the plug-in: its related files are ticked as soon as they are found.
      if (selected) relatedSelected = new Set(found.map((f) => f.path));
    } catch (error) {
      console.error(error);
    } finally {
      if (run === searchRun) searching = false;
    }
  }

  function toggleExpanded() {
    expanded = !expanded;
    if (expanded) void search();
    else {
      // Closed while searching: the results are of no use.
      searchRun++;
      searching = false;
    }
  }

  /** The plug-in's box ticks or unticks its related files with it. */
  function toggle() {
    relatedSelected = selected ? new Set() : new Set(related.map((f) => f.path));
    ontoggle();
  }

  function toggleRelated(path: string) {
    const next = new Set(relatedSelected);
    if (next.has(path)) next.delete(path);
    else next.add(path);
    relatedSelected = next;
  }

  /** `deletePluginAndRelatedFiles`. */
  async function deleteWithRelated() {
    const files = related.filter((f) => relatedSelected.has(f.path)).map((f) => f.path);
    if (files.length === 0) {
      onremove();
      return;
    }
    if (!(await confirmedRemoval())) return;
    busy = true;
    try {
      const result = await api.removePluginFiles([{ path: plugin.path, category: plugin.category, name: plugin.name }], files);
      if (result.error) {
        await api.showAlert(
          "critical",
          t("Deletion Failed"),
          t("Failed to delete plugin and related files. They may require additional permissions or may not exist."),
          [t("Okay")],
        );
      }
      related = [];
      relatedSelected = new Set();
      onremoved();
    } finally {
      busy = false;
    }
  }

  /** `deleteRelatedFile`. */
  async function deleteRelated(file: RelatedFile) {
    if (!(await confirmedRemoval())) return;
    const result = await api.removePluginFiles([], [file.path]);
    void updateUndoItems();
    if (result.gone.includes(file.path)) {
      related = related.filter((f) => f.path !== file.path);
      const next = new Set(relatedSelected);
      next.delete(file.path);
      relatedSelected = next;
    }
    if (result.error) {
      await api.showAlert(
        "critical",
        t("Deletion Failed"),
        t("Failed to delete '%@'. It may require additional permissions or may not exist.", file.name),
        [t("Okay")],
      );
    }
  }
</script>

<div class="line">
  <CircleCheckbox checked={selected} label={plugin.name} ontoggle={audio ? toggle : ontoggle} />

  <div class="box">
    <div class="main">
      <div class="kind-circle" style:--kind={look.color}>
        <Symbol name={look.icon} size={14} weight="medium" />
      </div>

      <div class="details">
        <span class="name">{plugin.name}</span>
        <span class="caption"><MiddleText text={t("Path: %@", plugin.path)} /></span>
        <div class="caption info">
          <span>{t("Category: %@", plugin.category)}</span>
          <span>•</span>
          <span>{t("Size: %@", sizeText)}</span>
        </div>
      </div>

      <div class="buttons">
        {#if busy}
          <span class="spinner" role="progressbar"></span>
        {/if}
        {#if audio}
          <button class="blue" disabled={busy} title={expanded ? t("Close related files search") : t("Search for related files")} onclick={toggleExpanded}>
            {expanded ? t("Close") : t("Search")}
          </button>
        {/if}
        <button class="blue" disabled={busy} title={t("Show in Finder")} onclick={() => void api.revealInFinder(plugin.path)}>{t("View")}</button>
        {#if !audio}<span class="separator"></span>{/if}
        <button
          class="red"
          disabled={busy}
          title={audio ? t("Delete plugin and selected related files") : t("Delete plugin")}
          onclick={() => (audio ? void deleteWithRelated() : onremove())}
        >
          {t("Delete")}
        </button>
      </div>
    </div>

    {#if audio && expanded}
      <div class="related">
        <div class="divider"></div>
        {#if searching}
          <div class="related-note">
            <span class="spinner" role="progressbar"></span>
            {t("Searching for related files...")}
          </div>
        {:else if related.length === 0}
          <div class="related-note">{t("No related files found")}</div>
        {:else}
          <div class="related-list">
            <span class="related-count">{t("%lld related files found", related.length)}</span>
            {#each related as file (file.path)}
              <div class="related-row">
                <button
                  class="related-check"
                  class:checked={relatedSelected.has(file.path)}
                  role="checkbox"
                  aria-checked={relatedSelected.has(file.path)}
                  aria-label={file.name}
                  onclick={() => toggleRelated(file.path)}
                >
                  <Symbol name={relatedSelected.has(file.path) ? "checkmark.circle.fill" : "circle"} size={10} />
                </button>
                <span class="related-icon"><Symbol name={file.isDirectory ? "folder.fill" : "doc.fill"} size={10} /></span>
                <div class="related-text">
                  <span class="related-name">{file.name}</span>
                  <span class="related-path"><MiddleText text={file.path} /></span>
                </div>
                <span class="related-size">{formatSize(file.size)}</span>
                <button class="blue" onclick={() => void api.revealInFinder(file.path)}>{t("View")}</button>
                <button class="red" title={t("Delete this file")} onclick={() => void deleteRelated(file)}>{t("Delete")}</button>
              </div>
            {/each}
          </div>
        {/if}
      </div>
    {/if}
  </div>
</div>

<style>
  .line {
    display: flex;
    align-items: center;
    gap: 15px;
  }
  .box {
    flex: 1;
    min-width: 0;
    border-radius: 8px;
    background: var(--secondary-bg);
    transition: background 0.2s var(--ease);
  }
  .box:hover {
    background: color-mix(in srgb, var(--secondary-bg) 80%, transparent);
  }
  .main {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 16px;
  }
  .kind-circle {
    flex: none;
    width: 32px;
    height: 32px;
    border-radius: 50%;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--kind);
    background: color-mix(in srgb, var(--kind) 20%, transparent);
  }
  .details {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .name {
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .caption {
    font-size: var(--font-caption);
    color: var(--secondary-text);
    min-width: 0;
  }
  .info {
    display: flex;
    gap: 8px;
  }
  .buttons {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .buttons button,
  .related-row button {
    font-size: var(--font-callout);
  }
  button:disabled {
    opacity: 0.5;
  }
  .separator {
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
  .related {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding-bottom: 8px;
  }
  .divider {
    height: 1px;
    margin: 0 16px;
    background: color-mix(in srgb, var(--primary-text) 10%, transparent);
  }
  .related-note {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 16px;
    font-size: var(--font-caption);
    color: var(--secondary-text);
  }
  .related-list {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 4px 0;
  }
  .related-count {
    padding: 0 16px;
    font-size: var(--font-caption);
    font-weight: 600;
  }
  .related-row {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 4px 16px;
  }
  .related-check {
    display: flex;
    color: var(--secondary-text);
  }
  .related-check.checked {
    color: var(--accent);
  }
  .related-icon {
    display: flex;
    justify-content: center;
    width: 12px;
    color: var(--secondary-text);
  }
  .related-text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .related-name {
    font-size: var(--font-caption);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .related-path,
  .related-size {
    font-size: 10px;
    color: var(--secondary-text);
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
