<!-- The dialogs that add a filter (NameFilterDialog, ExtensionFilterDialog, SizeFilterDialog,
     DateFilterDialog, TagsFilterDialog and CommentFilterDialog of Views/FileSearchView.swift):
     a title, the kind of filter, its value, Cancel and Add. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { closesOnEscape } from "../lib/escape";
  import { api } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import PopUpButton from "../settings/PopUpButton.svelte";
  import { MODES, dayStart, parseNumber, today, type FilterKind, type SearchFilter } from "./searchList";

  let { kind, onadd, oncancel }: { kind: Exclude<FilterKind, "kind">; onadd: (filter: SearchFilter) => void; oncancel: () => void } =
    $props();

  const TITLES: Record<Exclude<FilterKind, "kind">, [string, number]> = {
    name: ["Add Name Filter", 300],
    extension: ["Add Extension Filter", 400],
    size: ["Add Size Filter", 350],
    date: ["Add Date Filter", 300],
    tags: ["Add Tags Filter", 350],
    comment: ["Add Comment Filter", 350],
  };
  const DEFAULT_MODES: Record<Exclude<FilterKind, "kind">, string> = {
    name: "contains",
    extension: "includes",
    size: "greaterThan",
    date: "modifiedAfter",
    tags: "hasTag",
    comment: "contains",
  };
  const UNITS = [
    { value: 1_024, text: t("KB") },
    { value: 1_048_576, text: t("MB") },
    { value: 1_073_741_824, text: t("GB") },
  ];

  // svelte-ignore state_referenced_locally
  let mode = $state(DEFAULT_MODES[kind]);
  let value = $state("");
  let maxValue = $state("");
  let unit = $state(1_048_576);
  let date = $state(today());
  let endDate = $state(today());
  /** Whether the regular expression can be used (checked as it is typed). */
  let regexValid = $state(true);
  let field: HTMLInputElement | undefined = $state();

  const [title, width] = $derived(TITLES[kind]);
  const options = $derived((MODES[kind] as readonly (readonly [string, string])[]).map(([id, text]) => ({ value: id, text: t(text) })));
  const between = $derived(mode === "between" || mode === "createdBetween" || mode === "modifiedBetween");

  $effect(() => {
    if (kind !== "name" || mode !== "regex" || value === "") {
      regexValid = true;
      return;
    }
    const pattern = value;
    void api.checkNameRegex(pattern).then((ok) => {
      if (pattern === value) regexValid = ok;
    });
  });

  const canAdd = $derived.by(() => {
    switch (kind) {
      case "size":
        return parseNumber(value) !== null && (!between || parseNumber(maxValue) !== null);
      case "date":
        return date !== "" && (!between || endDate !== "");
      case "comment":
        return mode === "isEmpty" || value !== "";
      case "name":
        return value !== "" && regexValid;
      default:
        return value !== "";
    }
  });

  function shortDate(day: string): string {
    return new Intl.DateTimeFormat(undefined, { dateStyle: "short" }).format(new Date(dayStart(day) * 1000));
  }

  async function add() {
    if (!canAdd) return;
    switch (kind) {
      case "size": {
        const bytes = Math.round((parseNumber(value) ?? 0) * unit);
        const max = between ? Math.round((parseNumber(maxValue) ?? 0) * unit) : null;
        const [low, high] = await api.formatBinarySizes(max === null ? [bytes] : [bytes, max]);
        const label = max === null ? (low ?? "") : `${low} - ${high}`;
        onadd({ kind, mode: mode as never, value: bytes, max, label });
        return;
      }
      case "date": {
        const start = dayStart(date);
        const end = dayStart(between ? endDate : date, 1);
        const label = between ? `${shortDate(date)} - ${shortDate(endDate)}` : shortDate(date);
        onadd({ kind, mode: mode as never, start, end, label });
        return;
      }
      case "comment":
        onadd({ kind, mode: mode as never, value: mode === "isEmpty" ? "" : value });
        return;
      default:
        onadd({ kind, mode: mode as never, value } as SearchFilter);
    }
  }

  function keydown(event: KeyboardEvent) {
    if (event.key === "Enter" && !event.isComposing) {
      event.preventDefault();
      void add();
    }
  }

  $effect(() => closesOnEscape(() => oncancel()));

  onMount(() => field?.focus());
</script>

<svelte:window onkeydown={keydown} />

<div class="backdrop">
  <div class="sheet" role="dialog" aria-modal="true" aria-label={t(title)} style:min-width="{width}px">
    <h3>{t(title)}</h3>

    <div class="row">
      <span>{t("Filter Type")}</span>
      <PopUpButton value={mode} {options} label={t("Filter Type")} onchange={(m) => (mode = m)} />
    </div>

    {#if kind === "size"}
      <div class="row">
        <input bind:this={field} bind:value placeholder={t("Value")} aria-label={t("Value")} spellcheck="false" />
        <PopUpButton value={unit} options={UNITS} label={t("Unit")} onchange={(u) => (unit = u)} />
      </div>
      {#if between}
        <div class="row">
          <input bind:value={maxValue} placeholder={t("Max Value")} aria-label={t("Max Value")} spellcheck="false" />
          <span class="caption">{t("(same unit)")}</span>
        </div>
      {/if}
    {:else if kind === "date"}
      <label class="row">
        <span>{t("Date")}</span>
        <input type="date" bind:value={date} />
      </label>
      {#if between}
        <label class="row">
          <span>{t("End Date")}</span>
          <input type="date" bind:value={endDate} />
        </label>
      {/if}
    {:else if !(kind === "comment" && mode === "isEmpty")}
      {const placeholder = $derived(
        kind === "extension"
          ? t("Extensions (comma-separated, e.g., jpg,png,pdf)")
          : kind === "tags"
            ? mode === "hasAnyOfTags" || mode === "hasAllOfTags"
              ? t("Tag names (comma-separated)")
              : t("Tag name")
            : t("Value"),
      )}
      <input bind:this={field} bind:value class={{ invalid: !regexValid }} {placeholder} aria-label={placeholder} aria-invalid={!regexValid} spellcheck="false" />
    {/if}

    <div class="buttons">
      <button onclick={oncancel}>{t("Cancel")}</button>
      <button class="default" disabled={!canAdd} onclick={() => void add()}>{t("Add")}</button>
    </div>
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 200;
    display: flex;
    justify-content: center;
    align-items: flex-start;
    background: rgb(0 0 0 / 0.15);
  }
  .sheet {
    margin-top: var(--titlebar-height);
    padding: 16px;
    display: flex;
    flex-direction: column;
    align-items: stretch;
    gap: 20px;
    border-radius: 12px;
    background: color-mix(in srgb, var(--secondary-bg) 92%, transparent);
    backdrop-filter: blur(30px);
    box-shadow: 0 12px 40px rgb(0 0 0 / 0.35);
  }
  h3 {
    margin: 0;
    text-align: center;
    font-size: var(--font-body);
    font-weight: 600;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .row > input:not([type="date"]) {
    flex: 1;
  }
  input {
    min-width: 0;
    padding: 3px 6px;
    border: 1px solid color-mix(in srgb, var(--primary-text) 20%, transparent);
    border-radius: 5px;
    outline: none;
    background: var(--primary-bg);
    color: var(--primary-text);
    -webkit-user-select: text;
    user-select: text;
  }
  input:focus {
    border-color: var(--accent);
  }
  input.invalid {
    border-color: var(--red, #ff3b30);
  }
  .caption {
    font-size: var(--font-caption);
    color: var(--secondary-text);
  }
  .buttons {
    display: flex;
    justify-content: center;
    gap: 10px;
  }
  .buttons button {
    min-width: 70px;
    padding: 3px 12px;
    border-radius: 6px;
    background: color-mix(in srgb, var(--primary-text) 10%, transparent);
  }
  .buttons button.default {
    background: var(--accent);
    color: white;
  }
  .buttons button:disabled {
    opacity: 0.5;
  }
</style>
