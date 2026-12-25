<!-- The details of the app, over the right of the files view (port of SidebarView,
     AppDetailsHeaderView, AppDetails and ExtraOptions in Views/FilesView/FilesSidebarView.swift).
     A click anywhere on it closes it. The options menu: adoption by Homebrew, Lipo and the
     translations of the app, carried out by the files view. -->
<script lang="ts">
  import { untrack } from "svelte";
  import Symbol from "../lib/Symbol.svelte";
  import { api, iconURL, type AppDetails } from "../lib/api";
  import { language, t } from "../lib/i18n.svelte";
  import { popupBelow, type MenuEntry } from "../lib/menu";
  import { pref } from "../lib/prefs.svelte";

  let {
    app,
    totalText,
    spotlightText,
    sensitivity,
    onsensitivity,
    onclose,
    onoption,
  }: {
    app: AppDetails;
    totalText: string;
    /** The size of what only Spotlight found, which the total leaves out; null without any. */
    spotlightText: string | null;
    sensitivity: number;
    onsensitivity: (level: number) => void;
    onclose: () => void;
    onoption: (option: "adopt" | "lipo" | "autoPrune" | "chooseLanguages") => void;
  } = $props();

  const showOnLoad = pref("settings.files.showSidebarOnLoad");
  const LEVELS = [
    { title: "Strict", color: "var(--orange)" },
    { title: "Enhanced", color: "var(--green)" },
    { title: "Deep", color: "var(--red)" },
  ];
  // The slider moves freely; the search runs again once it is let go.
  let level = $state(untrack(() => sensitivity));
  let optionsButton: HTMLButtonElement | undefined = $state();

  const location = $derived(app.path.slice(0, app.path.lastIndexOf("/")) || "/");
  const badges = $derived(
    [
      app.webApp ? t("web") : null,
      app.wrapped ? "iOS" : null,
      app.arch === "empty" ? null : app.arch === "universal" ? t("universal") : app.arch,
      app.system ? t("system") : t("user"),
      app.cask !== null ? "brew" : null,
      app.sparkle ? "sparkle" : null,
      app.appStore ? "mas" : null,
      app.steam ? "steam" : null,
    ].filter((b): b is string => b !== null),
  );

  /** `formattedMDDate`: the long date of the language. */
  function date(seconds: number | null): string {
    if (seconds === null) return "--";
    return new Intl.DateTimeFormat(language(), { dateStyle: "long" }).format(new Date(seconds * 1000));
  }

  function showOptions(event: MouseEvent) {
    event.stopPropagation();
    if (!optionsButton) return;
    const entries: MenuEntry[] = [{ text: t("Show sidebar on view load"), checked: showOnLoad.value, action: () => (showOnLoad.value = !showOnLoad.value) }];
    // Adoption only for an app that neither the App Store nor Homebrew installed.
    if (!app.appStore && app.cask === null) {
      entries.push({ separator: true }, { text: t("Adopt with Homebrew"), action: () => onoption("adopt") });
    }
    entries.push({ separator: true });
    if (app.arch === "universal") entries.push({ text: t("Lipo Architectures"), action: () => onoption("lipo") });
    entries.push({
      text: t("Translations"),
      submenu: [
        { text: t("Auto Prune (Keep macOS Language)"), action: () => onoption("autoPrune") },
        { text: t("Choose Languages..."), action: () => onoption("chooseLanguages") },
      ],
    });
    popupBelow(optionsButton, entries);
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="overlay" onclick={onclose}>
  <aside class="sidebar">
    <div class="head">
      <img src={iconURL(app.path, 50)} alt="" width="50" height="50" />
      <h2>{app.name}</h2>
    </div>
    <div class="row">
      <span class="label">{t("Version")}</span>
      <span>{app.buildNumber ? `${app.version} (${app.buildNumber})` : app.version}</span>
    </div>
    <div class="row">
      <span class="label">{t("Bundle")}</span>
      <span class="value">{app.bundleIdentifier}</span>
    </div>
    <div class="row">
      <span class="label">{t("Total size of all files")}</span>
      <span>{totalText}</span>
    </div>
    {#if spotlightText !== null}
      <div class="row">
        <span class="label">{t("Other files found by Spotlight")}</span>
        <span>{spotlightText}</span>
      </div>
    {/if}
    <div class="badges">
      {#each badges as badge (badge)}<span class="badge">{badge}</span>{/each}
    </div>

    <div class="divider"></div>

    <div class="row">
      <span class="label">
        {t("Location")}
        <button
          class="folder"
          onclick={(event) => {
            event.stopPropagation();
            void api.revealInFinder(app.path);
          }}
          aria-label={t("Show in Finder")}
          title={t("Show in Finder")}
        >
          <Symbol name="folder" size={11} />
        </button>
      </span>
      <span class="value">{location}</span>
    </div>
    <div class="row"><span class="label">{t("Date Created")}</span><span>{date(app.creationDate)}</span></div>
    <div class="row"><span class="label">{t("Date Added")}</span><span>{date(app.dateAdded)}</span></div>
    <div class="row"><span class="label">{t("Modified Date")}</span><span>{date(app.contentChangeDate)}</span></div>
    <div class="row"><span class="label">{t("Last Used Date")}</span><span>{date(app.lastUsedDate)}</span></div>

    <div class="divider"></div>

    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="sensitivity" onclick={(event) => event.stopPropagation()}>
      <div class="sensitivity-head">
        <span class="label">{t("Custom Sensitivity")}</span>
        <span class="level" style:color={LEVELS[level]?.color}>{t(LEVELS[level]?.title ?? "Strict")}</span>
      </div>
      <div class="slider-line">
        <span class="end">{t("Fewer files")}</span>
        <input
          type="range"
          min="0"
          max="2"
          step="1"
          bind:value={level}
          style:--tint={LEVELS[level]?.color}
          style:--filled="{level * 50}%"
          onchange={() => onsensitivity(level)}
          aria-label={t("Custom Sensitivity")}
        />
        <span class="end">{t("Most files")}</span>
      </div>
    </div>

    <div class="spacer"></div>

    <div class="options">
      <span class="dismiss">{t("Click to dismiss")}</span>
      <button bind:this={optionsButton} class="options-button" onclick={showOptions}>
        <Symbol name="ellipsis.circle" size={13} />
        {t("Options")}
      </button>
    </div>
  </aside>
</div>

<style>
  .overlay {
    position: absolute;
    inset: 0;
    z-index: 40;
    display: flex;
    justify-content: flex-end;
    padding: 52px 20px 20px 0;
  }
  .sidebar {
    width: 250px;
    height: 100%;
    padding: 16px;
    display: flex;
    flex-direction: column;
    border-radius: 20px;
    background: color-mix(in srgb, var(--secondary-bg) 70%, transparent);
    backdrop-filter: blur(30px) saturate(1.6);
    box-shadow:
      inset 0 0 0 1px color-mix(in srgb, var(--primary-text) 10%, transparent),
      0 4px 16px rgb(0 0 0 / 0.12);
    overflow-y: auto;
  }
  :global(:root[data-scheme="light"]) .sidebar {
    box-shadow:
      inset 0 0 0 1px color-mix(in srgb, var(--primary-text) 20%, transparent),
      0 4px 16px rgb(0 0 0 / 0.08);
  }
  .head {
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 5px 0;
  }
  .head img {
    filter: drop-shadow(0 0 6px rgb(0 0 0 / 0.6));
  }
  h2 {
    margin: 0;
    padding: 4px 6px;
    font-size: var(--font-title3);
    font-weight: 700;
    text-align: center;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .row {
    display: flex;
    flex-direction: column;
    padding: 4px 0 9px;
  }
  .label {
    display: flex;
    align-items: center;
    gap: 2px;
    font-size: var(--font-subheadline);
    color: var(--secondary-text);
  }
  .value {
    overflow-wrap: anywhere;
  }
  .folder {
    display: flex;
    padding: 0 2px;
    color: var(--secondary-text);
  }
  .badges {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
    padding-bottom: 8px;
  }
  .badge {
    padding: 2px 6px;
    font-size: var(--font-footnote);
    border-radius: 999px;
    background: color-mix(in srgb, var(--primary-text) 10%, transparent);
  }
  .divider {
    height: 1px;
    margin: 5px 0;
    background: color-mix(in srgb, var(--primary-text) 10%, transparent);
  }
  .sensitivity {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 5px 0 8px;
  }
  .sensitivity-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .level {
    padding: 2px 6px;
    font-size: var(--font-caption);
    font-weight: 600;
    border-radius: 4px;
    background: var(--secondary-bg);
  }
  .slider-line {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  /* Slider(.tint): a thin track, filled in the colour of the level up to the knob. */
  .slider-line input {
    flex: 1 1 70px;
    min-width: 70px;
    height: 20px;
    margin: 0;
    background: transparent;
    -webkit-appearance: none;
    appearance: none;
  }
  .slider-line input::-webkit-slider-runnable-track {
    height: 4px;
    border-radius: 2px;
    background: linear-gradient(to right, var(--tint) var(--filled), color-mix(in srgb, var(--primary-text) 15%, transparent) var(--filled));
  }
  .slider-line input::-webkit-slider-thumb {
    -webkit-appearance: none;
    appearance: none;
    width: 18px;
    height: 18px;
    margin-top: -7px;
    border-radius: 50%;
    background: #fff;
    box-shadow:
      0 0 0 0.5px rgb(0 0 0 / 0.2),
      0 1px 3px rgb(0 0 0 / 0.3);
  }
  /* The two labels may wrap; the track keeps room between them. */
  .end {
    flex: 0 1 auto;
    font-size: 10px;
    line-height: 1.2;
    text-transform: uppercase;
    color: var(--secondary-text);
    overflow-wrap: anywhere;
  }
  .end:last-child {
    text-align: right;
  }
  .spacer {
    flex: 1;
  }
  .options {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .dismiss {
    font-size: var(--font-caption);
    color: color-mix(in srgb, var(--primary-text) 50%, transparent);
  }
  .options-button {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 3px 8px;
    border-radius: 6px;
    background: color-mix(in srgb, var(--primary-text) 8%, transparent);
  }
</style>
