<!-- One category of the categorized view (port of FileCategoryView in
     Views/FilesView/FileCategory.swift): a header with its chevron, its box, its name, the
     number of files and their size, then its files, indented. The files only Spotlight found are
     such a category too, without a box: each is ticked by itself. -->
<script lang="ts" generics="Row extends FileRow">
  import type { Snippet } from "svelte";
  import Symbol from "../lib/Symbol.svelte";
  import type { FileRow } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import FileDetailsItem from "./FileDetailsItem.svelte";
  import type { FileGroup } from "./fileList";

  let {
    group,
    sizeText,
    expanded,
    selected,
    ontoggleexpand,
    ontoggleselection = undefined,
    ontoggle,
    onunlink,
    item,
  }: {
    group: FileGroup<Row>;
    sizeText: string;
    expanded: boolean;
    selected: Set<string>;
    ontoggleexpand: () => void;
    /** None: no box for the whole category. */
    ontoggleselection?: ((allSelected: boolean) => void) | undefined;
    ontoggle: (file: Row) => void;
    onunlink?: (file: FileRow) => void;
    /** A line of another list (the orphaned files), instead of a file of an app. */
    item?: Snippet<[Row]>;
  } = $props();

  const count = $derived(group.files.filter((f) => selected.has(f.path)).length);
  const allSelected = $derived(count === group.files.length && count > 0);
  const someSelected = $derived(count > 0 && count < group.files.length);
</script>

<div class="category">
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="header" onclick={ontoggleexpand}>
    <button
      class="chevron"
      onclick={(event) => {
        event.stopPropagation();
        ontoggleexpand();
      }}
      aria-label={expanded ? t("Collapse") : t("Expand")}
      title={expanded ? t("Collapse") : t("Expand")}
    >
      <Symbol name={expanded ? "chevron.down" : "chevron.right"} size={10} />
    </button>
    {#if ontoggleselection}
      <button
        class="box"
        class:on={allSelected || someSelected}
        onclick={(event) => {
          event.stopPropagation();
          ontoggleselection(allSelected);
        }}
        aria-label={allSelected ? t("Deselect all files in this category") : t("Select all files in this category")}
        title={allSelected ? t("Deselect all files in this category") : t("Select all files in this category")}
      >
        <Symbol name={allSelected ? "checkmark.circle.fill" : someSelected ? "circle.lefthalf.filled" : "circle"} size={15} />
      </button>
    {/if}
    <span class="title">{t(group.category.title)}</span>
    <!-- Without a box, the files ticked are said even when the category is folded. -->
    <span class="count">({!ontoggleselection && count > 0 ? `${count}/` : ""}{group.files.length})</span>
    <span class="spacer"></span>
    <span class="count monospaced-digits">{sizeText}</span>
  </div>

  {#if expanded}
    <div class="files" role="list">
      {#each group.files as file, index (file.path)}
        {#if item}
          {@render item(file)}
        {:else}
          <FileDetailsItem {file} selected={selected.has(file.path)} ontoggle={() => ontoggle(file)} onunlink={onunlink ?? (() => {})} />
        {/if}
        {#if index < group.files.length - 1}<div class="divider"></div>{/if}
      {/each}
    </div>
  {/if}
</div>

<style>
  .header {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 0;
  }
  .chevron {
    display: flex;
    justify-content: center;
    width: 10px;
    color: var(--secondary-text);
  }
  .box {
    display: flex;
    color: var(--secondary-text);
  }
  .box.on {
    color: var(--accent);
  }
  .title {
    font-size: var(--font-body);
    font-weight: 600;
  }
  .count {
    font-size: var(--font-caption);
    color: var(--secondary-text);
  }
  .spacer {
    flex: 1;
  }
  .files {
    padding-left: 35px;
  }
  .divider {
    height: 1px;
    background: color-mix(in srgb, var(--primary-text) 10%, transparent);
  }
</style>
