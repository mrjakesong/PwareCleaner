<!-- The table of the File Search page (the `Table` of Views/FileSearchView.swift): a box to tick,
     the icon, Name (renamed in place), Type, Size (measured for a folder when its line is
     shown, `SizeCell`) and Modified; sorted by a click on a column title. Only the lines in
     view are drawn: a search of a whole disk finds hundreds of thousands of items. -->
<script lang="ts">
  import { untrack } from "svelte";
  import Symbol from "../lib/Symbol.svelte";
  import { api, iconURL } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import { popupAt } from "../lib/menu";
  import { typeText, type SearchRow, type SortColumn } from "./searchList";

  let {
    rows,
    selected,
    sortColumn,
    ascending,
    editingPath,
    folderSizes,
    sizeText,
    scrollIndicators,
    onselect,
    onsort,
    onrename,
    onrenamed,
    ondelete,
    ondeleteselected,
    onmeasure,
  }: {
    rows: SearchRow[];
    selected: Set<string>;
    sortColumn: SortColumn;
    ascending: boolean;
    editingPath: string | null;
    folderSizes: Map<string, number>;
    sizeText: (size: number) => string;
    scrollIndicators: boolean;
    onselect: (selected: Set<string>) => void;
    onsort: (column: SortColumn) => void;
    onrename: (row: SearchRow) => void;
    onrenamed: (row: SearchRow, name: string | null) => void;
    ondelete: (row: SearchRow) => void;
    ondeleteselected: () => void;
    onmeasure: (paths: string[]) => void;
  } = $props();

  const ROW_HEIGHT = 30;
  const OVERSCAN = 8;

  let scroller: HTMLDivElement | undefined = $state();
  let scrollTop = $state(0);
  let viewHeight = $state(400);
  /** The line a ⇧-click extends the selection from. */
  let anchor: string | null = null;
  let renameText = $state("");

  const first = $derived(Math.max(0, Math.floor(scrollTop / ROW_HEIGHT) - OVERSCAN));
  const last = $derived(Math.min(rows.length, Math.ceil((scrollTop + viewHeight) / ROW_HEIGHT) + OVERSCAN));
  const shown = $derived(rows.slice(first, last));

  // Folders in view are measured (`calculateFolderSize` on appear).
  $effect(() => {
    const wanted = shown.filter((r) => r.isDirectory && !untrack(() => folderSizes.has(r.path))).map((r) => r.path);
    if (wanted.length > 0) onmeasure(wanted);
  });

  $effect(() => {
    if (editingPath !== null) {
      renameText = untrack(() => rows.find((r) => r.path === editingPath)?.name ?? "");
      setTimeout(() => {
        const field = scroller?.querySelector<HTMLInputElement>("input.rename");
        field?.focus();
        field?.select();
      });
    }
  });

  const COLUMNS: { id: SortColumn; title: string }[] = [
    { id: "name", title: "Name" },
    { id: "type", title: "Type" },
    { id: "size", title: "Size" },
    { id: "dateModified", title: "Modified" },
  ];

  function click(event: MouseEvent, row: SearchRow, index: number) {
    if (event.shiftKey && anchor !== null) {
      const from = rows.findIndex((r) => r.path === anchor);
      if (from !== -1) {
        const [low, high] = from < index ? [from, index] : [index, from];
        onselect(new Set(rows.slice(low, high + 1).map((r) => r.path)));
        return;
      }
    }
    anchor = row.path;
    if (event.metaKey) {
      toggle(row);
    } else {
      onselect(new Set([row.path]));
    }
  }

  function toggle(row: SearchRow) {
    const next = new Set(selected);
    if (next.has(row.path)) next.delete(row.path);
    else next.add(row.path);
    onselect(next);
  }

  function keydown(event: KeyboardEvent) {
    if (editingPath !== null) return;
    // `onDeleteCommand`.
    if ((event.key === "Backspace" || event.key === "Delete") && selected.size > 0) {
      event.preventDefault();
      ondeleteselected();
    } else if (event.key === "a" && event.metaKey) {
      event.preventDefault();
      onselect(new Set(rows.map((r) => r.path)));
    }
  }

  function contextMenu(event: MouseEvent, row: SearchRow) {
    void popupAt(event, [
      { text: t("Rename"), action: () => onrename(row) },
      { text: t("View in Finder"), action: () => void api.revealInFinder(row.path) },
      { text: t("Copy Path"), action: () => void api.copyText(row.path) },
      { separator: true },
      { text: t("Delete"), action: () => ondelete(row) },
    ]);
  }

  function finishRename(row: SearchRow, keep: boolean) {
    if (editingPath !== row.path) return;
    onrenamed(row, keep && renameText !== "" && renameText !== row.name ? renameText : null);
  }
</script>

<div class="table" role="grid" aria-rowcount={rows.length} tabindex="0" onkeydown={keydown}>
  <div class="header" role="row">
    <span class="cell check"></span>
    <span class="cell icon"></span>
    {#each COLUMNS as column (column.id)}
      <button class="cell title {column.id}" role="columnheader" aria-sort={sortColumn === column.id ? (ascending ? "ascending" : "descending") : "none"} onclick={() => onsort(column.id)}>
        <span>{t(column.title)}</span>
        {#if sortColumn === column.id}
          <Symbol name={ascending ? "chevron.up" : "chevron.down"} size={9} />
        {/if}
      </button>
    {/each}
  </div>
  <div
    class="scroll"
    class:no-indicators={!scrollIndicators}
    bind:this={scroller}
    bind:clientHeight={viewHeight}
    onscroll={() => (scrollTop = scroller?.scrollTop ?? 0)}
    role="rowgroup"
  >
    <div class="spacer" style:height="{rows.length * ROW_HEIGHT}px">
      {#each shown as row, i (row.path)}
        {@const index = first + i}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <div
          class="row"
          class:selected={selected.has(row.path)}
          class:odd={index % 2 === 1}
          style:top="{index * ROW_HEIGHT}px"
          role="row"
          aria-selected={selected.has(row.path)}
          tabindex="-1"
          onclick={(e) => click(e, row, index)}
          oncontextmenu={(e) => contextMenu(e, row)}
        >
          <span class="cell check">
            <button
              onclick={(e) => {
                e.stopPropagation();
                toggle(row);
              }}
              aria-label={row.name}
              aria-pressed={selected.has(row.path)}
            >
              <Symbol name={selected.has(row.path) ? "checkmark.square.fill" : "square"} size={14} />
            </button>
          </span>
          <span class="cell icon"><img src={iconURL(row.path, 24)} alt="" width="24" height="24" /></span>
          <span class="cell name">
            {#if editingPath === row.path}
              <input
                class="rename"
                bind:value={renameText}
                onclick={(e) => e.stopPropagation()}
                onblur={() => finishRename(row, true)}
                onkeydown={(e) => {
                  if (e.key === "Enter") finishRename(row, true);
                  if (e.key === "Escape") finishRename(row, false);
                }}
                spellcheck="false"
                aria-label={t("Rename")}
              />
            {:else}
              {row.name}
            {/if}
          </span>
          <span class="cell type secondary">{typeText(row)}</span>
          <span class="cell size secondary monospaced-digits">
            {#if !row.isDirectory}
              {sizeText(row.size)}
            {:else if folderSizes.has(row.path)}
              {sizeText(folderSizes.get(row.path) ?? 0)}
            {:else}
              <span class="spinner" role="progressbar"></span>
            {/if}
          </span>
          <span class="cell dateModified secondary">{row.modifiedText}</span>
        </div>
      {/each}
    </div>
  </div>
</div>

<style>
  .table {
    outline: none;
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    border-top: 1px solid color-mix(in srgb, var(--primary-text) 10%, transparent);
  }
  .header,
  .row {
    display: flex;
    align-items: center;
  }
  .header {
    height: 28px;
    flex: none;
    border-bottom: 1px solid color-mix(in srgb, var(--primary-text) 10%, transparent);
    font-size: var(--font-subheadline);
    color: var(--secondary-text);
  }
  .cell {
    flex: none;
    padding: 0 6px;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .check,
  .icon {
    width: 40px;
    display: flex;
    justify-content: center;
  }
  .check button {
    display: flex;
    color: var(--secondary-text);
  }
  .row.selected .check button,
  .row .check button[aria-pressed="true"] {
    color: var(--blue, #0a84ff);
  }
  .name {
    flex: 1;
    min-width: 150px;
  }
  .type {
    width: 80px;
  }
  .size {
    width: 100px;
    display: flex;
    align-items: center;
  }
  .dateModified {
    width: 150px;
  }
  .title {
    display: flex;
    align-items: center;
    gap: 4px;
    height: 100%;
    text-align: left;
  }
  .title:hover {
    color: var(--primary-text);
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    outline: none;
  }
  .scroll.no-indicators {
    scrollbar-width: none;
  }
  .scroll.no-indicators::-webkit-scrollbar {
    display: none;
  }
  .spacer {
    position: relative;
  }
  .row {
    position: absolute;
    left: 0;
    right: 0;
    height: 30px;
    color: var(--primary-text);
  }
  .row.odd {
    background: color-mix(in srgb, var(--primary-text) 3%, transparent);
  }
  .row.selected {
    background: color-mix(in srgb, var(--accent) 25%, transparent);
  }
  .secondary {
    color: var(--secondary-text);
  }
  .rename {
    width: 100%;
    border: none;
    outline: 1px solid var(--accent);
    border-radius: 3px;
    background: var(--primary-bg);
    color: var(--primary-text);
    -webkit-user-select: text;
    user-select: text;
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
