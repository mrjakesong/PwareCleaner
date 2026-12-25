<!-- Translations › Choose Languages... (port of TranslationSelectionSheet.swift): the
     languages of the app, the preferred ones first with a star, ticked to be removed. -->
<script lang="ts">
  import Symbol from "../lib/Symbol.svelte";
  import StandardSheet from "../lib/StandardSheet.svelte";
  import { api } from "../lib/api";
  import { language, t } from "../lib/i18n.svelte";

  let {
    appName,
    appPath,
    onconfirm,
    oncancel,
  }: { appName: string; appPath: string; onconfirm: (codes: string[], total: number) => void; oncancel: () => void } = $props();

  type Language = { code: string; preferred: boolean; fileCount: number; displayName: string };

  let languages = $state<Language[] | null>(null);
  let selected = $state(new Set<string>());
  let search = $state("");

  $effect(() => {
    const path = appPath;
    languages = null;
    selected = new Set();
    const names = new Intl.DisplayNames([language()], { type: "language" });
    const nameOf = (code: string) => {
      try {
        return names.of(code) ?? code;
      } catch {
        return code;
      }
    };
    void api
      .appLanguages(path)
      .then((found) => {
        if (path !== appPath) return;
        const collator = new Intl.Collator(language(), { sensitivity: "base" });
        languages = found
          .map((l) => ({ ...l, displayName: nameOf(l.code) }))
          .sort((a, b) => (a.preferred !== b.preferred ? (a.preferred ? -1 : 1) : collator.compare(a.displayName, b.displayName)));
      })
      .catch(() => (languages = []));
  });

  const all = $derived(languages ?? []);
  const visible = $derived.by(() => {
    const query = search.trim().toLocaleLowerCase(language());
    if (query === "") return all;
    return all.filter((l) => l.displayName.toLocaleLowerCase(language()).includes(query) || l.code.toLowerCase().includes(query));
  });
  const allSelected = $derived(visible.length > 0 && visible.every((l) => selected.has(l.code)));
  const noneSelected = $derived(!visible.some((l) => selected.has(l.code)));

  /** Select All and Deselect All: the languages the filter shows; those it hides keep their box. */
  function tickShown(on: boolean) {
    const next = new Set(selected);
    for (const { code } of visible) {
      if (on) next.add(code);
      else next.delete(code);
    }
    selected = next;
  }

  function toggle(code: string) {
    const next = new Set(selected);
    if (next.has(code)) next.delete(code);
    else next.add(code);
    selected = next;
  }

  function confirm() {
    if (selected.size === 0) return;
    onconfirm([...selected], all.length);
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

<StandardSheet title={t("Choose Translations to Remove")} width={600} height={500} onclose={oncancel}>
  {#snippet content()}
    <div class="body">
      <div class="subtitle">
        <span class="headline">{appName}</span>
        <span class="caption">
          {#if languages === null}
            {t("Loading languages...")}
          {:else if all.length === 0}
            {t("No translations found")}
          {:else}
            {t("Languages to remove: %lld of %lld", selected.size, all.length)}
          {/if}
        </span>
      </div>

      {#if languages === null}
        <div class="state">
          <span class="spinner" role="progressbar" aria-label={t("Finding available languages...")}></span>
          <span class="callout secondary">{t("Finding available languages...")}</span>
        </div>
      {:else if all.length === 0}
        <div class="state">
          <span class="warning"><Symbol name="exclamationmark.triangle" size={48} /></span>
          <span class="title3">{t("No translations found")}</span>
          <span class="callout secondary centered">{t("This app has no removable language translation files.")}</span>
        </div>
      {:else}
        <div class="search">
          <span class="secondary"><Symbol name="magnifyingglass" size={13} /></span>
          <input bind:value={search} placeholder={t("Filter languages...")} spellcheck="false" aria-label={t("Filter languages...")} />
          {#if search !== ""}
            <button class="secondary" onclick={() => (search = "")} aria-label={t("Clear text")} title={t("Clear text")}>
              <Symbol name="xmark.circle.fill" size={13} />
            </button>
          {/if}
        </div>
        <div class="divider"></div>
        <div class="list">
          {#each visible as item, index (item.code)}
            <div class="row" class:odd={index % 2 === 1}>
              <button
                class="check"
                class:checked={selected.has(item.code)}
                role="checkbox"
                aria-checked={selected.has(item.code)}
                aria-label={item.displayName}
                onclick={() => toggle(item.code)}
              >
                <Symbol name={selected.has(item.code) ? "checkmark.square.fill" : "square"} size={13} />
              </button>
              <span class="callout">{item.displayName}</span>
              <span class="caption2 secondary">({item.code})</span>
              {#if item.preferred}
                <span class="star" title={t("Preferred language")}><Symbol name="star.fill" size={9} /></span>
              {/if}
            </div>
          {/each}
        </div>
      {/if}
    </div>
  {/snippet}
  {#snippet selectionControls()}
    {#if languages !== null && all.length > 0}
      <div class="controls">
        <button class="link" disabled={allSelected || visible.length === 0} onclick={() => tickShown(true)}>{t("Select All")}</button>
        <button class="link" disabled={noneSelected} onclick={() => tickShown(false)}>{t("Deselect All")}</button>
      </div>
    {/if}
  {/snippet}
  {#snippet actionButtons()}
    <div class="actions">
      <button class="push" onclick={oncancel}>{t("Cancel")}</button>
      <button class="push default" disabled={selected.size === 0} onclick={confirm}>{t("Remove Selected")}</button>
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
  }
  .caption2 {
    font-size: var(--font-caption2);
  }
  .callout {
    font-size: var(--font-callout);
  }
  .title3 {
    font-size: var(--font-title3);
    font-weight: 600;
  }
  .secondary {
    color: var(--secondary-text);
    display: flex;
  }
  .centered {
    text-align: center;
    padding: 0 40px;
  }
  .warning {
    color: var(--orange);
    display: flex;
  }
  .star {
    color: var(--orange);
    display: flex;
  }
  .state {
    flex: 1;
    min-height: 200px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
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
  .row {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 16px;
  }
  .row.odd {
    background: color-mix(in srgb, var(--secondary-text) 5%, transparent);
  }
  .check {
    display: flex;
    margin-right: 2px;
    color: var(--secondary-text);
  }
  .check.checked {
    color: var(--blue);
  }
  .controls {
    display: flex;
    gap: 12px;
  }
  .link {
    font-size: var(--font-caption);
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
