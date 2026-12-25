<!-- The details of an app of the Updates page (Views/AppsUpdaterView/UpdateDetailView.swift):
     icon, name, versions, the actions (Update, Skip, Hide, Adopt), the release notes, the
     date, the source and the changelog; adoption for an app without updater; "up to date". -->
<script lang="ts">
  import Symbol from "../lib/Symbol.svelte";
  import { api, iconURL, type UpdateRow, type UpdateStatus } from "../lib/api";
  import { language, t } from "../lib/i18n.svelte";
  import { pref } from "../lib/prefs.svelte";
  import { sanitizeHtml, textLines } from "../lib/sanitize";
  import ActionButton, { type Action } from "./ActionButton.svelte";
  import CaskAdoption from "./CaskAdoption.svelte";
  import { scan, updater } from "./updaterState.svelte";
  import { detailVersion, shown } from "./versions";

  let { row }: { row: UpdateRow } = $props();

  const scrollIndicators = pref("settings.interface.scrollIndicators");
  let adoptionSheet = $state(false);

  const nonPrimaryRegion = $derived(row.source === "App Store" && row.foundInRegion !== null && row.foundInRegion !== updater.state.region);
  const pieces = $derived(detailVersion(row, t("build")));
  const notes = $derived.by(() => {
    if (!row.notesHtml) return null;
    const html = sanitizeHtml(row.notesHtml);
    // HTML that collapsed into one line is shown as the plain text it was (`lineCount == 1`).
    if (textLines(html) === 1 && !/<br|<p|<li/i.test(html)) {
      const plain = row.fetchedNotes ?? row.releaseDescription ?? "";
      return { plain };
    }
    return { html };
  });

  /** `formatDate`: medium style, else the text as it is. */
  const releaseDate = $derived.by(() => {
    if (row.releaseTime !== null) {
      return new Intl.DateTimeFormat(language(), { dateStyle: "medium" }).format(new Date(row.releaseTime * 1000));
    }
    return row.releaseDate;
  });

  /** `buildNumberTooltip`. */
  const buildTooltip = $derived.by(() => {
    const installed = row.app.buildNumber;
    const available = row.availableBuild;
    if ((installed?.length ?? 0) <= 6 && (available?.length ?? 0) <= 6) return undefined;
    if (row.source === "Current") return installed ? t("Build: %@", installed) : undefined;
    const parts: string[] = [];
    if (installed) parts.push(t("Installed: %@", installed));
    if (available) parts.push(t("Available: %@", available));
    return parts.join(" → ");
  });

  function statusText(status: UpdateStatus): string {
    switch (status.kind) {
      case "idle":
        return "";
      case "downloading":
        return t("Downloading...");
      case "extracting":
        return t("Extracting...");
      case "installing":
        return t("Installing...");
      case "completed":
        return t("Completed");
      case "failed":
        return t("Failed: %@", status.message);
    }
  }

  function openInAppStore() {
    if (row.appStoreUrl) void api.updaterOpenInAppStore(row.appStoreUrl).catch(() => {});
  }

  function hide(skip: string | null) {
    void api.updaterHide(row.id, skip);
  }

  /** The warning before updating an App Store app another way (`showMASWarning`). */
  async function warnAppStore() {
    const name = row.source === "Sparkle" ? "Sparkle" : row.source === "Homebrew" ? "Homebrew" : t("this source");
    const skip = row.availableVersion !== null ? t("Skip %@", shown(row.availableVersion, row.source)) : t("Skip This Version");
    const answer = await api.showAlert(
      "warning",
      t("App Store App Detected"),
      t(
        "This app was installed from the App Store. Updating it via %@ will:\n• Break the App Store receipt and licensing\n• Remove the app from App Store tracking\n• Prevent future App Store updates\n\nProceed with caution.",
        name,
      ),
      [t("Update Anyway"), skip, t("Cancel")],
    );
    if (answer === 0) void api.updaterUpdate(row.id);
    else if (answer === 1) hide(row.availableVersion);
  }

  function update() {
    if ((row.isIosApp || nonPrimaryRegion) && row.appStoreUrl) openInAppStore();
    else if (row.app.isAppStore && row.source !== "App Store") void warnAppStore();
    else void api.updaterUpdate(row.id);
  }

  const adopt: Action = { title: t("Adopt"), color: "accent", run: () => (adoptionSheet = true) };

  const actions = $derived.by((): { primary: Action; secondary: Action[]; background: "green" | "primary" | "secondary" } => {
    if (row.source === "Current") {
      return {
        primary: { title: t("Hide %@", row.app.appName), color: "red", run: () => hide(null) },
        secondary: row.app.cask === null ? [adopt] : [],
        background: "secondary",
      };
    }
    if (row.source === "Unsupported") {
      return { primary: { title: t("Hide"), color: "red", run: () => hide(null) }, secondary: [], background: "primary" };
    }
    const secondary: Action[] = [];
    if (row.availableVersion !== null) {
      const version = row.availableVersion;
      secondary.push({ title: t("Skip %@", shown(version, row.source)), color: "orange", run: () => hide(version) });
    }
    secondary.push({ title: t("Hide"), color: "red", run: () => hide(null) });
    if (row.source !== "Homebrew" && row.app.cask === null) secondary.push(adopt);
    return {
      primary: {
        title: row.isIosApp || nonPrimaryRegion ? t("Update in App Store") : t("Update"),
        color: "white",
        // After a failure, the update can be tried again (it needed a new scan).
        disabled: row.status.kind !== "idle" && row.status.kind !== "failed",
        run: update,
      },
      secondary,
      background: "green",
    };
  });

  function adopted() {
    adoptionSheet = false;
    void scan(["Homebrew"], true);
  }

  /** Links of the notes open in the browser. */
  function clickNotes(event: MouseEvent) {
    const link = (event.target as Element).closest("a");
    if (!link) return;
    event.preventDefault();
    const href = link.getAttribute("href") ?? "";
    if (/^https?:\/\//i.test(href)) void api.openPath(href);
  }
</script>

<div class="detail">
  <div class="header">
    <img src={iconURL(row.app.path, 80)} alt="" width="80" height="80" />
    <div class="titles">
      <div class="title-line">
        <span class="name">{row.app.appName}</span>
        {#if row.source === "Sparkle" && row.isPreRelease}
          <span class="green" title={t("Pre-release")}><Symbol name="flask.fill" size={15} /></span>
        {/if}
        {#if row.source === "App Store" && row.appStoreUrl}
          <button class="accent" title={t("View in App Store")} aria-label={t("View in App Store")} onclick={openInAppStore}>
            <Symbol name="storefront.fill" size={15} />
          </button>
        {/if}
        {#if row.source === "Unsupported"}
          <span class="orange" title={t("Unsupported")}><Symbol name="exclamationmark.triangle.fill" size={15} /></span>
        {/if}
        <span class="spacer"></span>
        {#if row.status.kind !== "idle"}
          <span class="status caption" class:green={row.status.kind === "completed"} class:red={row.status.kind === "failed"}>
            {statusText(row.status)}
            {#if row.status.kind !== "completed" && row.status.kind !== "failed"}
              <span class="ring" style:--progress={row.progress}></span>
            {/if}
          </span>
        {/if}
        {#key row.id}
          <ActionButton primary={actions.primary} secondary={actions.secondary} background={actions.background} />
        {/key}
      </div>
      <span class="version" title={buildTooltip}>
        {#each pieces as piece, index (index)}<span class={piece.tone}>{piece.text}</span>{/each}
      </span>
      {#if nonPrimaryRegion && row.foundInRegion}
        <span class="caption orange">{t("Found in %@ App Store. Open in App Store to update.", row.foundInRegion)}</span>
      {/if}
    </div>
  </div>

  <div class="divider"></div>

  {#if row.source === "Unsupported"}
    {#key row.id}
      <CaskAdoption path={row.app.path} appName={row.app.appName} onadopted={adopted} />
    {/key}
  {:else if row.source === "Current"}
    <div class="center">
      <span class="green"><Symbol name="checkmark.circle.fill" size={48} /></span>
      <span class="title2">{t("App is up to date")}</span>
    </div>
  {:else}
    {#if notes}
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions (links only) -->
      <div class="notes" class:no-indicators={!scrollIndicators.value} onclick={clickNotes}>
        {#if "html" in notes}
          <div class="html">{@html notes.html}</div>
        {:else}
          <pre class="plain">{notes.plain}</pre>
        {/if}
      </div>
    {:else}
      <div class="center callout secondary">{t("No release notes were found")}</div>
    {/if}
    <div class="divider"></div>
    <div class="metadata subheadline">
      <span>{releaseDate ?? t("No Release Date")}</span>
      <span>
        {row.source}
        {#if row.isIosApp}<span class="caption secondary">(iOS)</span>{/if}
      </span>
      {#if row.releaseNotesLink && /^https?:\/\//i.test(row.releaseNotesLink)}
        <button class="blue" onclick={() => void api.openPath(row.releaseNotesLink ?? "")}>{t("View Changelog")}</button>
      {:else}
        <span>{t("No Changelog")}</span>
      {/if}
    </div>
  {/if}
</div>

{#if adoptionSheet}
  <CaskAdoption path={row.app.path} appName={row.app.appName} sheet onclose={() => (adoptionSheet = false)} onadopted={adopted} />
{/if}

<style>
  .detail {
    height: 100%;
    display: flex;
    flex-direction: column;
    gap: 20px;
    padding: 52px 15px 0;
  }
  .header {
    display: flex;
    gap: 16px;
  }
  img {
    flex: none;
    border-radius: 16px;
  }
  .titles {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .title-line {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .name {
    font-size: var(--font-title);
    font-weight: 700;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .title-line button {
    display: flex;
  }
  .spacer {
    flex: 1;
  }
  .status {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--secondary-text);
  }
  .ring {
    width: 20px;
    height: 20px;
    border-radius: 50%;
    background:
      radial-gradient(closest-side, var(--primary-bg) 70%, transparent 72%),
      conic-gradient(var(--accent) calc(var(--progress) * 100%), color-mix(in srgb, var(--primary-text) 15%, transparent) 0);
  }
  .version {
    font-size: var(--font-title3, 15px);
  }
  .old {
    color: var(--orange);
  }
  .new {
    color: var(--green);
  }
  .divider {
    height: 1px;
    flex: none;
    background: color-mix(in srgb, var(--primary-text) 10%, transparent);
  }
  .center {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 8px;
  }
  .notes {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 0 5px;
    -webkit-user-select: text;
    user-select: text;
  }
  .notes.no-indicators {
    scrollbar-width: none;
  }
  .notes.no-indicators::-webkit-scrollbar {
    display: none;
  }
  .html :global(a) {
    color: var(--blue);
  }
  .html :global(h1),
  .html :global(h2),
  .html :global(h3),
  .html :global(h4) {
    font-size: var(--font-body);
    font-weight: 700;
    margin: 8px 0 4px;
  }
  .html :global(ul),
  .html :global(ol) {
    margin: 4px 0;
    padding-left: 20px;
  }
  .html :global(p) {
    margin: 4px 0;
  }
  .plain {
    margin: 0;
    white-space: pre-wrap;
    font-family: inherit;
  }
  .metadata {
    display: grid;
    grid-template-columns: 1fr 1fr 1fr;
    justify-items: center;
    padding: 5px 0 10px;
  }
  .title2 {
    font-size: var(--font-title2);
  }
  .callout {
    font-size: var(--font-callout);
  }
  .subheadline {
    font-size: var(--font-subheadline);
  }
  .caption {
    font-size: var(--font-caption);
  }
  .secondary {
    color: var(--secondary-text);
  }
  .green {
    color: var(--green);
  }
  .orange {
    color: var(--orange);
  }
  .red {
    color: var(--red);
  }
  .accent {
    color: var(--accent);
  }
  .blue {
    color: var(--blue);
  }
</style>
