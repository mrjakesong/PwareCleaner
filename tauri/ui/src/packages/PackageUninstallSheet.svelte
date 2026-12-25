<!-- The Uninstall sheet (PackageUninstallSheet of Views/PackageView.swift): the files of the
     package still there, all ticked, a filter, Select/Deselect All, Cancel and Move to Trash. -->
<script lang="ts">
  import Symbol from "../lib/Symbol.svelte";
  import MiddleText from "../lib/MiddleText.svelte";
  import StandardSheet from "../lib/StandardSheet.svelte";
  import type { PackageRow } from "../lib/api";
  import { language, t } from "../lib/i18n.svelte";
  import { filterFiles } from "./packageList";

  let {
    pkg,
    files,
    onconfirm,
    oncancel,
  }: {
    pkg: PackageRow;
    /** null while the files are read. */
    files: string[] | null;
    onconfirm: (files: string[]) => void;
    oncancel: () => void;
  } = $props();

  let search = $state("");
  let selected = $state(new Set<string>());
  let ticked = false;

  // All ticked once the files are known.
  $effect(() => {
    if (files !== null && !ticked) {
      ticked = true;
      selected = new Set(files);
    }
  });

  const all = $derived(files ?? []);
  const visible = $derived(filterFiles(all, search, language()));
  const allSelected = $derived(visible.length > 0 && visible.every((f) => selected.has(f)));

  /** Select or Deselect All: the files the filter shows; those it hides keep their box. */
  function toggleAll() {
    const next = new Set(selected);
    for (const file of visible) {
      if (allSelected) next.delete(file);
      else next.add(file);
    }
    selected = next;
  }

  function toggle(file: string) {
    const next = new Set(selected);
    if (next.has(file)) next.delete(file);
    else next.add(file);
    selected = next;
  }

  function confirm() {
    if (selected.size === 0 || all.length === 0) return;
    onconfirm(all.filter((f) => selected.has(f)));
  }

  function keydown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      event.preventDefault();
      oncancel();
    } else if (event.key === "Enter" && !(event.target instanceof HTMLInputElement)) {
      event.preventDefault();
      confirm();
    }
  }
</script>

<svelte:window onkeydown={keydown} />

<StandardSheet title={t("Uninstall Package")} width={600} height={500} onclose={oncancel}>
  {#snippet content()}
    <div class="body">
      <div class="subtitle">
        <span class="headline">{pkg.displayName}</span>
        <span class="caption monospaced-digits">{t("Selected files: %lld of %lld", selected.size, all.length)}</span>
      </div>

      <div class="search">
        <span class="secondary"><Symbol name="magnifyingglass" size={13} /></span>
        <input bind:value={search} placeholder={t("Filter files...")} spellcheck="false" aria-label={t("Filter files...")} />
        {#if search !== ""}
          <button class="secondary" onclick={() => (search = "")} aria-label={t("Clear text")} title={t("Clear text")}>
            <Symbol name="xmark.circle.fill" size={13} />
          </button>
        {/if}
      </div>

      <div class="divider"></div>

      {#if files === null}
        <div class="loading">
          <span class="spinner" role="progressbar" aria-label={t("Loading package files...")}></span>
          <span class="callout secondary">{t("Loading package files...")}</span>
        </div>
      {:else}
        <div class="list">
          {#each visible as file, index (file)}
            <div class="file" class:odd={index % 2 === 1}>
              <button
                class="check"
                class:checked={selected.has(file)}
                role="checkbox"
                aria-checked={selected.has(file)}
                aria-label={file}
                onclick={() => toggle(file)}
              >
                <Symbol name={selected.has(file) ? "checkmark.square.fill" : "square"} size={13} />
              </button>
              <span class="caption path"><MiddleText text={file} /></span>
            </div>
          {/each}
        </div>
      {/if}
    </div>
  {/snippet}
  {#snippet selectionControls()}
    <button class="accent" disabled={visible.length === 0} onclick={toggleAll}>
      {allSelected ? t("Deselect All") : t("Select All")}
    </button>
  {/snippet}
  {#snippet actionButtons()}
    <div class="actions">
      <button class="push" onclick={oncancel}>{t("Cancel")}</button>
      <button class="push default" disabled={selected.size === 0 || all.length === 0} onclick={confirm}>{t("Move to Trash")}</button>
    </div>
  {/snippet}
</StandardSheet>

<style>
  .body {
    height: 100%;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .subtitle {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
  }
  .headline {
    font-weight: 600;
  }
  .caption {
    font-size: var(--font-caption);
    color: var(--secondary-text);
    min-width: 0;
  }
  .callout {
    font-size: var(--font-callout);
  }
  .secondary {
    color: var(--secondary-text);
    display: flex;
  }
  .search {
    display: flex;
    align-items: center;
    gap: 8px;
    padding-top: 12px;
  }
  .search input {
    flex: 1;
    min-width: 0;
    border: none;
    outline: none;
    background: transparent;
    -webkit-user-select: text;
    user-select: text;
  }
  .search input::placeholder {
    color: var(--secondary-text);
  }
  .divider {
    height: 1px;
    margin-top: 12px;
    background: color-mix(in srgb, var(--primary-text) 10%, transparent);
  }
  .loading {
    flex: 1;
    min-height: 200px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
  }
  .list {
    flex: 1;
    min-height: 0;
    max-height: 400px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 8px 0;
  }
  .file {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 4px 16px;
  }
  .file.odd {
    background: color-mix(in srgb, var(--secondary-text) 5%, transparent);
  }
  .check {
    display: flex;
    color: var(--secondary-text);
  }
  .check.checked {
    color: var(--blue);
  }
  .path {
    flex: 1;
    color: var(--primary-text);
  }
  .accent {
    color: var(--accent);
  }
  button:disabled {
    opacity: 0.5;
  }
  .actions {
    display: flex;
    gap: 10px;
  }
  .push {
    padding: 3px 14px;
    border-radius: 6px;
    background: color-mix(in srgb, var(--primary-text) 10%, transparent);
  }
  .push.default {
    color: white;
    background: var(--accent);
  }
  .spinner {
    width: 24px;
    height: 24px;
    border-radius: 50%;
    border: 3px solid color-mix(in srgb, var(--primary-text) 15%, transparent);
    border-top-color: var(--secondary-text);
    animation: spin 0.9s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
