<!-- The panel of the Updates page's "Hidden" button (UpdaterDetailsSidebar.swift): the sources
     checked and their options, the App Store's reset, the apps shown or not, the hidden apps and
     the Debug switch. A click beside it closes it. -->
<script lang="ts">
  import Symbol from "../lib/Symbol.svelte";
  import CircleCheckbox from "../lib/CircleCheckbox.svelte";
  import { api, iconURL, type HiddenUpdate, type UpdateSource } from "../lib/api";
  import { language, t } from "../lib/i18n.svelte";
  import { popupBelow } from "../lib/menu";
  import { getPref, setPref } from "../lib/prefs.svelte";
  import { appState } from "../state.svelte";
  import { displaySettings, saveDisplay, saveSources, scan, sourcesSettings, updater } from "./updaterState.svelte";

  let { onclose }: { onclose: () => void } = $props();

  const sources = $derived(sourcesSettings());
  const display = $derived(displaySettings());
  let resetting = $state(false);
  let addButton: HTMLButtonElement | undefined = $state();

  function setSource(source: UpdateSource, enabled: boolean) {
    const next = structuredClone($state.snapshot(sources));
    if (source === "App Store") next.appStore.enabled = enabled;
    if (source === "Homebrew") next.homebrew.enabled = enabled;
    if (source === "Sparkle") next.sparkle.enabled = enabled;
    saveSources(next);
    if (enabled) void scan([source]);
    else void api.updaterClearSource(source);
  }

  function toggleAutoUpdates() {
    const next = structuredClone($state.snapshot(sources));
    next.homebrew.showAutoUpdates = !next.homebrew.showAutoUpdates;
    saveSources(next);
    void scan(["Homebrew"]);
  }

  function togglePreReleases() {
    const next = structuredClone($state.snapshot(sources));
    next.sparkle.includePreReleases = !next.sparkle.includePreReleases;
    saveSources(next);
    if (next.sparkle.includePreReleases) void scan(["Sparkle"]);
    else void api.updaterRemovePreReleases();
  }

  function setDisplay(key: "showCurrent" | "showUnsupported", value: boolean) {
    saveDisplay({ ...$state.snapshot(display), [key]: value });
  }

  async function resetAppStore() {
    const answer = await api.showAlert(
      "warning",
      t("Reset App Store?"),
      t("This will:\n• Quit App Store and related processes\n• Clear download cache\n• Fix stuck or failed downloads\n\nYou may need to sign in again."),
      [t("Reset"), t("Cancel")],
    );
    if (answer !== 0) return;
    resetting = true;
    try {
      await api.updaterAppStoreReset();
      await api.showAlert("informational", t("App Store reset successfully"), "", [t("Okay")]);
      setTimeout(() => void scan(["App Store"], true), 1000);
    } catch (error) {
      await api.showAlert("critical", t("Reset failed: %@", String(error)), "", [t("Okay")]);
    } finally {
      resetting = false;
    }
  }

  /** The apps that can still be hidden by hand, by name. */
  function showAddMenu(event: MouseEvent) {
    event.stopPropagation();
    if (!addButton) return;
    const hidden = new Set(updater.state.hidden.map((h) => h.bundleIdentifier));
    const collator = new Intl.Collator(language(), { sensitivity: "base" });
    const apps = appState.apps.filter((a) => !hidden.has(a.bundleIdentifier)).sort((a, b) => collator.compare(a.name, b.name));
    void popupBelow(
      addButton,
      apps.length === 0
        ? [{ header: t("All updates are hidden") }]
        : apps.map((a) => ({ text: a.name, action: () => void api.updaterHideApp(a.path) })),
    );
  }

  const SOURCE_ICONS: Record<UpdateSource, string> = {
    "App Store": "storefront.fill",
    Homebrew: "mug",
    Sparkle: "sparkles",
    Unsupported: "questionmark.circle",
    Current: "checkmark.circle",
  };
  const SOURCE_COLORS: Record<UpdateSource, string> = {
    "App Store": "var(--blue)",
    Homebrew: "var(--orange)",
    Sparkle: "var(--purple)",
    Unsupported: "var(--gray)",
    Current: "var(--green)",
  };

  function sourceTitle(source: UpdateSource): string {
    return source === "Unsupported" || source === "Current" ? t(source) : source;
  }

  function hiddenLabel(row: HiddenUpdate): string {
    return row.skipped !== null ? t("(Skipped %@)", row.skipped) : t("(Hidden)");
  }

  function setDebug(value: boolean) {
    setPref("settings.updater.debugLogging", value);
    if (value) void scan();
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions (the Hidden button closes it from the keyboard) -->
<div class="backdrop" onclick={(event) => event.target === event.currentTarget && onclose()}>
  <aside class="panel">
    <div class="section">
      <span class="headline">{t("Categories")}</span>
      <div class="line">
        <CircleCheckbox checked={sources.appStore.enabled} label="App Store" ontoggle={() => setSource("App Store", !sources.appStore.enabled)} />
        <span class="label"><Symbol name="storefront.fill" size={10} /> App Store</span>
        <span class="spacer"></span>
        {#if resetting}
          <span class="spinner small" role="progressbar"></span>
        {:else}
          <button class="blue" title={t("Reset App Store (fixes stuck downloads)")} aria-label={t("Reset App Store (fixes stuck downloads)")} onclick={() => void resetAppStore()}>
            <Symbol name="wrench.fill" size={13} />
          </button>
        {/if}
      </div>
      <div class="line">
        <CircleCheckbox checked={sources.homebrew.enabled} label="Homebrew" ontoggle={() => setSource("Homebrew", !sources.homebrew.enabled)} />
        <span class="label"><Symbol name="mug" size={10} /> Homebrew</span>
        <span class="spacer"></span>
        <button
          class={{ orange: sources.homebrew.showAutoUpdates }}
          title={sources.homebrew.showAutoUpdates ? t("Hide auto-updating apps from Homebrew") : t("Show auto-updating apps in Homebrew")}
          aria-label={sources.homebrew.showAutoUpdates ? t("Hide auto-updating apps from Homebrew") : t("Show auto-updating apps in Homebrew")}
          onclick={toggleAutoUpdates}
        >
          <Symbol name="square.and.arrow.up.fill" size={13} />
        </button>
      </div>
      <div class="line">
        <CircleCheckbox checked={sources.sparkle.enabled} label="Sparkle" ontoggle={() => setSource("Sparkle", !sources.sparkle.enabled)} />
        <span class="label"><Symbol name="sparkles" size={10} /> Sparkle</span>
        <span class="spacer"></span>
        <button
          class={{ green: sources.sparkle.includePreReleases }}
          title={sources.sparkle.includePreReleases ? t("Disable pre-releases") : t("Enable pre-releases")}
          aria-label={sources.sparkle.includePreReleases ? t("Disable pre-releases") : t("Enable pre-releases")}
          onclick={togglePreReleases}
        >
          <Symbol name={sources.sparkle.includePreReleases ? "flask.fill" : "flask"} size={13} />
        </button>
      </div>
      <div class="line" title={t("Show apps that are already up-to-date")}>
        <CircleCheckbox checked={display.showCurrent} label={t("Current")} ontoggle={() => setDisplay("showCurrent", !display.showCurrent)} />
        <span class="label"><Symbol name="checkmark.circle" size={10} /> {t("Current")}</span>
      </div>
      <div class="line" title={t("Show apps without a supported update mechanism")}>
        <CircleCheckbox checked={display.showUnsupported} label={t("Unsupported")} ontoggle={() => setDisplay("showUnsupported", !display.showUnsupported)} />
        <span class="label"><Symbol name="questionmark.circle" size={10} /> {t("Unsupported")}</span>
      </div>
    </div>

    <div class="divider"></div>

    <div class="section grow">
      <div class="line">
        <span class="headline">{t("Hidden")}</span>
        <span class="headline secondary">({updater.state.hidden.length})</span>
        <span class="spacer"></span>
        <button bind:this={addButton} class="accent" title={t("Manually hide an app from update checks")} aria-label={t("Manually hide an app from update checks")} onclick={showAddMenu}>
          <Symbol name="plus.circle.fill" size={15} />
        </button>
      </div>
      {#if updater.state.hidden.length === 0}
        <span class="caption secondary italic">{t("No hidden updates")}</span>
      {:else}
        <div class="hidden-list">
          {#each updater.state.hidden as row (row.bundleIdentifier + row.source)}
            <div class="hidden-row">
              <img src={iconURL(row.path, 32)} alt="" width="32" height="32" />
              <div class="hidden-texts">
                <span class="caption">{row.appName} <span class="secondary">{hiddenLabel(row)}</span></span>
                <span class="caption2 secondary">
                  <span style:color={SOURCE_COLORS[row.source]}><Symbol name={SOURCE_ICONS[row.source]} size={9} /></span>
                  {sourceTitle(row.source)}
                </span>
              </div>
              <button class="accent" title={t("Unhide update")} aria-label={t("Unhide update")} onclick={() => void api.updaterUnhide(row.bundleIdentifier, row.source)}>
                <Symbol name="eye" size={13} />
              </button>
            </div>
          {/each}
        </div>
      {/if}
    </div>

    <div class="footer">
      <span class="caption secondary">{t("Click to dismiss")}</span>
      <span class="spacer"></span>
      <span class="line" title={t("Enable verbose logging and bundle cache flushing for troubleshooting")}>
        <CircleCheckbox checked={getPref("settings.updater.debugLogging")} label={t("Debug")} ontoggle={() => setDebug(!getPref("settings.updater.debugLogging"))} />
        <span class="caption orange">{t("Debug")}</span>
      </span>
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
  .panel {
    width: 280px;
    margin: 52px 20px 20px 0;
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 14px;
    border-radius: 12px;
    background: var(--secondary-bg);
    box-shadow: 0 8px 30px rgb(0 0 0 / 0.25);
  }
  .section {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .grow {
    flex: 1;
    min-height: 0;
    gap: 8px;
  }
  .line {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .line button {
    display: flex;
    color: var(--secondary-text);
  }
  .label {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: var(--font-caption);
    color: var(--secondary-text);
  }
  .spacer {
    flex: 1;
  }
  .divider {
    height: 1px;
    background: color-mix(in srgb, var(--primary-text) 10%, transparent);
  }
  .headline {
    font-weight: 600;
  }
  .hidden-list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .hidden-row {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px;
    border-radius: 6px;
    background: color-mix(in srgb, var(--secondary-text) 10%, transparent);
  }
  .hidden-row:hover {
    background: color-mix(in srgb, var(--secondary-text) 15%, transparent);
  }
  .hidden-row img {
    border-radius: 6px;
  }
  .hidden-texts {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .hidden-texts span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .hidden-row button {
    display: flex;
  }
  .footer {
    display: flex;
    align-items: center;
  }
  .caption {
    font-size: var(--font-caption);
  }
  .caption2 {
    font-size: 9px;
  }
  .secondary {
    color: var(--secondary-text);
  }
  .italic {
    font-style: italic;
  }
  .line button.orange,
  .orange {
    color: var(--orange);
  }
  .line button.green {
    color: var(--green);
  }
  .line button.blue {
    color: var(--blue);
  }
  .line button.accent,
  .hidden-row .accent {
    color: var(--accent);
  }
  .spinner.small {
    width: 13px;
    height: 13px;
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
