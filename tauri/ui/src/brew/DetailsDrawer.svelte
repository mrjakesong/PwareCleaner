<!-- The details of a package in a panel on the right (PackageDetailsSidebar.swift and
     PackageDetailsDrawer, FormulaDetailsView, CaskDetailsView and their sections of
     Views/Brew/SearchInstallSection.swift); a click beside it closes it. -->
<script lang="ts">
  import { onMount } from "svelte";
  import Symbol from "../lib/Symbol.svelte";
  import { api, type BrewDetails } from "../lib/api";
  import { language, t } from "../lib/i18n.svelte";
  import { pref } from "../lib/prefs.svelte";
  import { brew, brewErrorText, infoKey, install, installedPackage } from "./brewState.svelte";
  import type { BrowseRow } from "./browseList";

  let { row, onclose }: { row: BrowseRow; onclose: () => void } = $props();

  const scrollIndicators = pref("settings.interface.scrollIndicators");

  let details = $state<BrewDetails | null>(null);
  let installation = $state<{ files: number; size: number } | null>(null);
  let installationSize = $state("");
  let loading = $state(true);
  let error = $state("");

  const installed = $derived(installedPackage(row.name, row.isCask));
  const busy = $derived(brew.busy[infoKey(row.name, row.isCask)]);
  const installedFormulae = $derived(new Set(brew.formulae.map((p) => p.name)));

  onMount(async () => {
    try {
      const found = await api.brewDetails(row.name, row.isCask, installed && !row.isCask ? installed.version : null);
      details = found.details;
      installation = found.installation;
      if (found.installation) installationSize = (await api.formatSizes([found.installation.size]))[0] ?? "";
    } catch (failure) {
      error = brewErrorText(failure);
    } finally {
      loading = false;
    }
  });

  function count(value: number): string {
    return value.toLocaleString(language());
  }

  /** `DeprecationWarningBanner.formatReason`. */
  function reason(text: string): string {
    if (text === "fails_gatekeeper_check") return t("Does not pass macOS Gatekeeper check");
    return text.replaceAll("_", " ").replace(/\b\p{L}/gu, (c) => c.toLocaleUpperCase(language()));
  }

  function kegOnlyText(d: BrewDetails): string {
    if (d.kegOnlyExplanation) return d.kegOnlyExplanation;
    switch (d.kegOnlyReason) {
      case ":provided_by_macos":
        return t("macOS already provides this software");
      case ":versioned_formula":
        return t("This is a versioned formula");
      case ":shadowed_by_macos":
        return t("Shadowed by macOS");
      default:
        return t("Not symlinked to Homebrew prefix");
    }
  }

  const ARCHITECTURES = { intel: "Intel only", arm: "Apple Silicon only", universal: "Universal (Intel & Apple Silicon)" } as const;

  function openLink(url: string) {
    if (/^https?:\/\//i.test(url)) void api.openPath(url);
  }

  function keydown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      event.preventDefault();
      onclose();
    }
  }
</script>

<svelte:window onkeydown={keydown} />

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions (Escape closes it from the keyboard) -->
<div class="backdrop" onclick={(event) => event.target === event.currentTarget && onclose()}>
  <aside class="drawer" aria-label={t("Details")}>
    {#if loading}
      <div class="center">
        <span class="spinner large" role="progressbar"></span>
        <span class="caption">{t("Loading package details...")}</span>
      </div>
    {:else if details}
      {@const d = details}
      <div class="scroll" class:no-indicators={!scrollIndicators.value}>
        <div class="names">
          {#if d.isCask && d.displayNames.length > 0}
            <span class="title2">{d.displayNames.join(", ")}</span>
            <span class="callout medium">{d.name}</span>
          {:else}
            <span class="title2">{d.name}</span>
          {/if}
          {#if d.version}
            <div class="line caption">
              <span>v{d.version}</span>
              {#if d.isCask && d.autoUpdates}<span class="green small">(auto_updates)</span>{/if}
              {#if !d.isCask && installed?.isPinned}<span class="orange"><Symbol name="pin.fill" size={10} /></span>{/if}
            </div>
          {/if}
        </div>

        {#if d.deprecated}
          <div class="banner orange-bg">
            <span class="banner-title"><Symbol name="exclamationmark.triangle.fill" size={12} />{t("DEPRECATED")}</span>
            {#if d.deprecationReason}<span class="caption primary">{t("Reason: %@", reason(d.deprecationReason))}</span>{/if}
            {#if d.deprecationDate}<span class="caption primary">{t("Since: %@", d.deprecationDate)}</span>{/if}
          </div>
        {/if}
        {#if d.disabled}
          <div class="banner red-bg">
            <span class="banner-title"><Symbol name="xmark.circle.fill" size={12} />{t("DISABLED")}</span>
            {#if d.disableReason}<span class="caption primary">{t("Reason: %@", reason(d.disableReason))}</span>{/if}
            {#if d.disableDate}<span class="caption primary">{t("Since: %@", d.disableDate)}</span>{/if}
          </div>
        {/if}

        {#if d.replacementFormula || d.replacementCask}
          <div class="box accent-bg">
            <span class="caption strong primary">{t("📦 Recommended Replacements")}</span>
            {#each [[d.replacementFormula, false], [d.replacementCask, true]] as const as [name, cask] (String(cask))}
              {#if name}
                <button
                  class="replacement"
                  disabled={!!brew.busy[infoKey(name, cask)]}
                  onclick={() => void install(name, cask, name)}
                >
                  {#if brew.busy[infoKey(name, cask)]}
                    <span class="spinner" role="progressbar"></span>
                  {:else}
                    <Symbol name="arrow.down.circle.fill" size={11} />
                  {/if}
                  {t("Install %@", name)}
                  <span class="small secondary">({cask ? "cask" : "formula"})</span>
                </button>
              {/if}
            {/each}
          </div>
        {/if}

        {#if d.isCask && (d.minimumMacos || d.architecture)}
          <div class="box blue-bg">
            <span class="caption strong primary">{t("💻 System Requirements")}</span>
            {#if d.minimumMacos}<span class="caption primary">• macOS: {d.minimumMacos}</span>{/if}
            {#if d.architecture}<span class="caption primary">• {t("Architecture: %@", t(ARCHITECTURES[d.architecture]))}</span>{/if}
          </div>
        {/if}

        {#if d.analytics}
          {@const a = d.analytics}
          {@const periods = [
            [a.install365d, "365 days"],
            [a.install90d, "90 days"],
            [a.install30d, "30 days"],
          ].filter(([value]) => value !== null) as [number, string][]}
          <div class="box accent-bg">
            <span class="caption strong primary">{t("📊 Popularity")}</span>
            <div class="periods">
              {#each periods as [value, label], index (label)}
                {#if index > 0}<span class="divider-v"></span>{/if}
                <div class="period">
                  <span class="title3 monospaced-digits">{count(value)}</span>
                  <span class="small secondary">{t(label)}</span>
                </div>
              {/each}
            </div>
          </div>
        {/if}

        <div class="divider"></div>

        {#if d.service}
          <div class="box purple-bg">
            <span class="caption strong primary">{t("⚙️ Service/Daemon")}</span>
            {#if d.service.run.length > 0}
              <span class="small secondary">{t("Run Command:")}</span>
              <span class="caption primary medium selectable">{d.service.run.join(" ")}</span>
            {/if}
            {#if d.service.runType}<span class="caption primary">• {t("Run Type: %@", d.service.runType)}</span>{/if}
            {#if d.service.workingDir}<span class="caption primary">• {t("Working Directory: %@", d.service.workingDir)}</span>{/if}
            {#if d.service.keepAlive}<span class="caption green">• {t("Keep Alive: Always")}</span>{/if}
          </div>
        {/if}

        {#if d.description}
          <div class="field"><span class="caption">{t("Description")}</span><span class="caption primary">{d.description}</span></div>
        {/if}
        {#if d.homepage}
          <div class="field">
            <span class="caption">{t("Homepage")}</span>
            <button class="link caption" onclick={() => openLink(d.homepage ?? "")}>{d.homepage}</button>
          </div>
        {/if}
        {#if d.license}
          <div class="field"><span class="caption">{t("License")}</span><span class="caption primary">{d.license}</span></div>
        {/if}
        {#if d.tap}
          <div class="field"><span class="caption">{t("Tap")}</span><span class="caption primary">{d.tap}</span></div>
        {/if}
        {#if !d.isCask}
          <div class="field">
            <span class="caption">{t("Installation")}</span>
            <span class="caption primary">{d.bottled ? t("Bottled (pre-built binary)") : t("From source")}</span>
            {#if installation}
              <span class="caption">({t("%lld files", installation.files)}, {installationSize})</span>
            {/if}
          </div>
          {#if d.kegOnly}
            <div class="box blue-bg">
              <span class="caption strong primary">{t("🔒 Keg-Only")}</span>
              <span class="caption">{kegOnlyText(d)}</span>
            </div>
          {/if}
          {#if d.requirements}
            <div class="field"><span class="caption">{t("Requirements")}</span><span class="caption primary">{d.requirements}</span></div>
          {/if}
        {/if}
        {#if d.conflicts.length > 0}
          <div class="box yellow-bg">
            <span class="caption strong primary">{t("⚠️ Conflicts With")}</span>
            {#if d.conflictReasons.length === d.conflicts.length}
              {#each d.conflicts as conflict, index (conflict)}
                <span class="caption primary">{conflict}: {d.conflictReasons[index]}</span>
              {/each}
            {:else}
              <span class="caption primary">{d.conflicts.join(", ")}</span>
            {/if}
          </div>
        {/if}
        {#if !d.isCask}
          {#each [[d.aliases, "Aliases"], [d.versionedFormulae, "Other Versions"], [d.optionalDependencies, "Optional Dependencies"], [d.recommendedDependencies, "Recommended Dependencies"], [d.usesFromMacos, "Uses from macOS"]] as const as [list, label] (label)}
            {#if list.length > 0}
              <div class="field"><span class="caption">{t(label)}</span><span class="caption primary">{list.join(", ")}</span></div>
            {/if}
          {/each}
        {:else}
          {#if d.artifacts.length > 0}
            <div class="field">
              <span class="caption">{t("Artifacts")}</span>
              {#each d.artifacts as artifact, index (index)}<span class="caption primary">• {artifact}</span>{/each}
            </div>
          {/if}
          {#each [[d.url, "Download URL"], [d.appcast, "Appcast URL"]] as const as [url, label] (label)}
            {#if url}
              <div class="field">
                <span class="caption">{t(label)}</span>
                <button class="link caption truncate" title={url} onclick={() => openLink(url)}>{url}</button>
              </div>
            {/if}
          {/each}
        {/if}

        {#if d.dependencies.length > 0 || d.buildDependencies.length > 0}
          <div class="field">
            <span class="caption">{t("Dependencies")}</span>
            {#each [[d.dependencies, "Runtime:"], [d.buildDependencies, "Build only:"]] as const as [list, label] (label)}
              {#if list.length > 0}
                {#if d.buildDependencies.length > 0}<span class="small secondary indent">{t(label)}</span>{/if}
                {#each list as dependency (dependency)}
                  <span class="caption primary indent"
                    >• {dependency}
                    {#if installedFormulae.has(dependency)}<span class="green">✓</span>{:else}<span class="red">✗</span>{/if}</span
                  >
                {/each}
              {/if}
            {/each}
          </div>
        {/if}

        {#if d.caveats}
          <div class="field"><span class="caption">{t("Notes")}</span><span class="caption primary selectable pre">{d.caveats}</span></div>
        {/if}
      </div>

      <div class="install">
        {#if busy === "installing"}
          <span class="callout secondary busy"><span class="spinner" role="progressbar"></span>{t("Installing...")}</span>
        {:else if installed}
          <span class="callout green medium">{t("Installed")}</span>
        {:else}
          <button class="prominent" onclick={() => void install(row.name, row.isCask, d.name, true)}>{t("Install")}</button>
        {/if}
      </div>
    {:else}
      <div class="center"><span class="caption selectable">{error}</span></div>
    {/if}
  </aside>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 70;
    display: flex;
    justify-content: flex-end;
  }
  .drawer {
    width: 300px;
    margin: 52px 20px 20px 0;
    display: flex;
    flex-direction: column;
    border-radius: 12px;
    background: var(--secondary-bg);
    box-shadow: 0 8px 30px rgb(0 0 0 / 0.25);
    overflow: hidden;
  }
  .center {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    padding: 16px;
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding: 16px;
  }
  .scroll.no-indicators {
    scrollbar-width: none;
  }
  .scroll.no-indicators::-webkit-scrollbar {
    display: none;
  }
  .names,
  .field,
  .box,
  .banner {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .box,
  .banner {
    padding: 16px;
    border-radius: 8px;
  }
  .accent-bg {
    background: color-mix(in srgb, var(--accent) 10%, transparent);
  }
  .blue-bg {
    background: color-mix(in srgb, var(--blue) 10%, transparent);
  }
  .purple-bg {
    background: color-mix(in srgb, var(--purple) 10%, transparent);
  }
  .yellow-bg {
    background: color-mix(in srgb, #ffcc00 10%, transparent);
  }
  .orange-bg {
    background: color-mix(in srgb, var(--orange) 80%, transparent);
  }
  .red-bg {
    background: color-mix(in srgb, var(--red) 80%, transparent);
  }
  .banner-title {
    display: flex;
    align-items: center;
    gap: 6px;
    font-weight: 700;
  }
  .title2 {
    font-size: var(--font-title2);
    font-weight: 700;
  }
  .title3 {
    font-size: var(--font-title3);
    font-weight: 700;
  }
  .callout {
    font-size: var(--font-callout);
  }
  .medium {
    font-weight: 500;
  }
  .caption {
    font-size: var(--font-caption);
    color: var(--secondary-text);
  }
  .small {
    font-size: var(--font-caption2);
  }
  .strong {
    font-weight: 600;
  }
  .primary {
    color: var(--primary-text);
  }
  .secondary {
    color: var(--secondary-text);
  }
  .green {
    color: var(--green);
  }
  .red {
    color: var(--red);
  }
  .orange {
    display: inline-flex;
    color: var(--orange);
  }
  .line {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .indent {
    padding-left: 8px;
  }
  .selectable {
    -webkit-user-select: text;
    user-select: text;
    cursor: text;
  }
  .pre {
    white-space: pre-wrap;
  }
  .link {
    text-align: left;
    color: var(--accent);
    word-break: break-all;
  }
  .truncate {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    word-break: normal;
  }
  .replacement {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: var(--font-caption);
    color: var(--accent);
  }
  .replacement:disabled {
    opacity: 0.6;
  }
  .periods {
    display: flex;
    align-items: center;
  }
  .period {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
  }
  .divider-v {
    width: 1px;
    height: 40px;
    background: color-mix(in srgb, var(--primary-text) 10%, transparent);
  }
  .divider {
    flex: none;
    height: 1px;
    background: color-mix(in srgb, var(--primary-text) 10%, transparent);
  }
  .install {
    flex: none;
    display: flex;
    align-items: center;
    justify-content: center;
    height: 44px;
    margin: 16px;
  }
  .busy {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .prominent {
    padding: 4px 16px;
    border-radius: 6px;
    font-size: var(--font-callout);
    color: white;
    background: var(--accent);
  }
  .spinner {
    width: 12px;
    height: 12px;
    border-radius: 50%;
    border: 2px solid color-mix(in srgb, var(--primary-text) 15%, transparent);
    border-top-color: var(--secondary-text);
    animation: spin 0.9s linear infinite;
  }
  .spinner.large {
    width: 22px;
    height: 22px;
    border-width: 3px;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
