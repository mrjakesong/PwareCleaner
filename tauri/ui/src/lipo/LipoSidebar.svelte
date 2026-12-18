<!-- The Info sidebar of the Lipo page (Views/LipoView/LipoSidebarView.swift): what lipo does,
     space saved, excluded apps, and the Options menu. A click beside it closes it. -->
<script lang="ts">
  import Symbol from "../lib/Symbol.svelte";
  import { iconURL, type AppRow } from "../lib/api";
  import { language, t } from "../lib/i18n.svelte";
  import { popupBelow } from "../lib/menu";
  import { pref } from "../lib/prefs.svelte";

  let {
    excluded,
    apps,
    totalSaved,
    approximate,
    onclose,
    onunexclude,
  }: {
    excluded: string[];
    apps: AppRow[];
    totalSaved: string;
    approximate: string;
    onclose: () => void;
    onunexclude: (path: string) => void;
  } = $props();

  const prune = pref("settings.lipo.pruneTranslations");
  const minSavings = pref("settings.lipo.filterMinSavings");
  let full = $state(false);
  let optionsButton: HTMLButtonElement | undefined = $state();

  const SHORT = "App lipo targets the Mach-O binaries inside your universal app bundles and removes any unused architectures...";
  const FULL =
    "App lipo targets the Mach-O binaries inside your universal app bundles and removes any unused architectures, such as x86_64 or arm64, leaving only the architectures your computer actually supports. The list shows only universal type apps, not your full app list. After lipo, the green portion will be removed from your app's binary. It's recommended to open an app at least once before lipo to make sure macOS has cached the signature. Privileged Helper is required to perform this action on certain applications.";

  /** Excluded apps still installed, by name. */
  const rows = $derived.by(() => {
    const collator = new Intl.Collator(language(), { sensitivity: "base" });
    return excluded
      .map((path) => apps.find((a) => a.path === path))
      .filter((a): a is AppRow => a !== undefined)
      .sort((a, b) => collator.compare(a.name, b.name));
  });

  function showOptions(event: MouseEvent) {
    event.stopPropagation();
    if (!optionsButton) return;
    void popupBelow(optionsButton, [
      { text: t("Remove unused languages during lipo"), checked: prune.value, action: () => (prune.value = !prune.value) },
      { text: t("Only show apps with savings of 1MB+"), checked: minSavings.value, action: () => (minSavings.value = !minSavings.value) },
    ]);
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions (Info closes it from the keyboard) -->
<div class="backdrop" onclick={(event) => event.target === event.currentTarget && onclose()}>
  <aside class="sidebar">
    <div class="section">
      <p class="caption">{full ? t(FULL) : t(SHORT)}</p>
      <button class="link" onclick={() => (full = !full)}>{full ? t("Less") : t("More")}</button>
    </div>
    <div class="divider"></div>
    <div class="section">
      <div class="pair"><span>{t("Total Saved:")}</span><span class="green">{totalSaved}</span></div>
      <div class="pair"><span>{t("Approximate Savings:")}</span><span class="secondary">{approximate}</span></div>
    </div>
    <div class="divider"></div>
    <div class="section grow">
      <span class="medium">{t("Excluded Apps")}</span>
      {#if rows.length === 0}
        <span class="caption italic">{t("No apps excluded")}</span>
      {:else}
        <div class="excluded">
          {#each rows as app (app.path)}
            <div class="excluded-row">
              <img src={iconURL(app.path, 20)} alt="" width="20" height="20" />
              <div class="names">
                <span class="callout">{app.name}</span>
                <span class="footnote">{app.version}</span>
              </div>
              <button class="remove" title={t("Remove from exclusion list")} aria-label={t("Remove from exclusion list")} onclick={() => onunexclude(app.path)}>
                <Symbol name="minus.circle" size={13} />
              </button>
            </div>
          {/each}
        </div>
      {/if}
    </div>
    <div class="options">
      <button bind:this={optionsButton} class="options-button" onclick={showOptions}>
        <Symbol name="ellipsis.circle" size={13} />
        {t("Options")}
      </button>
    </div>
  </aside>
</div>

<style>
  .backdrop {
    position: absolute;
    inset: 0;
    z-index: 50;
    display: flex;
    justify-content: flex-end;
  }
  .sidebar {
    width: 280px;
    margin: 52px 10px 10px 0;
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    border-radius: 12px;
    background: var(--secondary-bg);
    box-shadow: 0 8px 30px rgb(0 0 0 / 0.25);
  }
  .section {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .grow {
    flex: 1;
    min-height: 0;
  }
  .caption {
    margin: 0;
    font-size: var(--font-caption);
    color: var(--secondary-text);
  }
  .italic {
    font-style: italic;
  }
  .link {
    align-self: flex-start;
    font-size: var(--font-caption);
    color: var(--accent);
  }
  .divider {
    height: 1px;
    background: color-mix(in srgb, var(--primary-text) 10%, transparent);
  }
  .pair {
    display: flex;
    justify-content: space-between;
    font-size: var(--font-callout);
  }
  .green {
    color: var(--green);
  }
  .secondary {
    color: var(--secondary-text);
  }
  .medium {
    font-weight: 500;
  }
  .excluded {
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .excluded-row {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 4px 6px;
    border-radius: 6px;
    background: color-mix(in srgb, var(--primary-text) 5%, transparent);
  }
  .names {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .callout {
    font-size: var(--font-callout);
  }
  .footnote {
    font-size: var(--font-footnote);
    color: var(--secondary-text);
  }
  .remove {
    display: flex;
    color: var(--red);
  }
  .options {
    display: flex;
    justify-content: flex-end;
  }
  .options-button {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 3px 10px;
    border-radius: 6px;
    background: color-mix(in srgb, var(--primary-text) 10%, transparent);
  }
</style>
