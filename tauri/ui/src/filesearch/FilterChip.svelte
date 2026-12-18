<!-- FilterChip of Views/FileSearchView.swift: the text of a filter in a capsule with a remove
     button; a name filter's value can be changed by clicking it. -->
<script lang="ts">
  import Symbol from "../lib/Symbol.svelte";
  import { api } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import { filterText, type SearchFilter } from "./searchList";

  let { filter, onupdate, onremove }: { filter: SearchFilter; onupdate: (filter: SearchFilter) => void; onremove: () => void } = $props();

  let editing = $state(false);
  let text = $state("");
  let field: HTMLInputElement | undefined = $state();

  function edit() {
    if (filter.kind !== "name") return;
    text = filter.value;
    editing = true;
    setTimeout(() => field?.focus());
  }

  async function commit() {
    if (!editing || filter.kind !== "name") return;
    editing = false;
    // An empty value or an invalid expression keeps the filter as it was.
    if (text === "" || text === filter.value) return;
    if (filter.mode === "regex" && !(await api.checkNameRegex(text))) return;
    onupdate({ ...filter, value: text });
  }
</script>

<span class="chip">
  {#if editing}
    <input
      bind:this={field}
      bind:value={text}
      onblur={() => void commit()}
      onkeydown={(e) => {
        if (e.key === "Enter") void commit();
        if (e.key === "Escape") editing = false;
      }}
      spellcheck="false"
      aria-label={filterText(filter)}
    />
  {:else if filter.kind === "name"}
    <button class="text" onclick={edit}>{filterText(filter)}</button>
  {:else}
    <span class="text">{filterText(filter)}</span>
  {/if}
  <button class="remove" onclick={onremove} aria-label={t("Remove")} title={t("Remove")}>
    <Symbol name="xmark.circle.fill" size={11} />
  </button>
</span>

<style>
  .chip {
    flex: none;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 10px;
    border-radius: 999px;
    background: var(--secondary-bg);
    font-size: var(--font-caption);
  }
  .text {
    color: var(--primary-text);
    white-space: nowrap;
  }
  input {
    min-width: 60px;
    max-width: 200px;
    border: none;
    outline: none;
    background: transparent;
    font-size: var(--font-caption);
    color: var(--primary-text);
    -webkit-user-select: text;
    user-select: text;
  }
  .remove {
    display: flex;
    color: var(--secondary-text);
  }
</style>
