<!-- The update sheet of the main window (AlinFoundation's UpdateContentView): the installed
     and GitHub versions, the notes of the newest release, the progress, Update / Restart and
     Close; "Force Update" in the context menu of the buttons. -->
<script lang="ts">
  import { closesOnEscape } from "../lib/escape";
  import { api } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import { popupAt } from "../lib/menu";
  import ReleaseNotes from "./ReleaseNotes.svelte";
  import { ignoredRelease, selfUpdate } from "./selfUpdate.svelte";

  let { appName, onclose = undefined }: { appName: string; onclose?: (() => void) | undefined } = $props();

  const state = $derived(selfUpdate.state);
  const latest = $derived(state.releases[0]);
  const hasUpdate = $derived(state.updateAvailable || state.forceUpdate);
  const ignored = $derived(ignoredRelease());
  const title = $derived.by(() => {
    if (!hasUpdate) return t("No Update 😌");
    if (state.forceUpdate) return t("Force Re-download 🔄");
    if (state.force) return t("No Update 😌");
    return state.progress !== 1 ? t("Update Available 🥳") : t("Completed 🚀");
  });
  /** The tag without its "v": the Swift app showed "GitHub: vv1.2.0". */
  const githubVersion = $derived((latest?.tag ?? "").replace(/^[vV]/, ""));

  function close() {
    void api.selfUpdateCloseSheet();
    onclose?.();
  }

  $effect(() => closesOnEscape(close));

  function forceMenu(event: MouseEvent) {
    void popupAt(event, [
      {
        text: t("Force Update"),
        action: () => {
          close();
          void api.selfUpdateCheck(true, false, true);
        },
      },
    ]);
  }

  /** `downloadUpdate`, after `ensureAppIsInApplicationsFolder`. */
  async function update() {
    const placement = await api.selfUpdatePlacement();
    if (!placement.inApplications) {
      const answer = await api.showAlert(
        "warning",
        t("Attention!"),
        t("To avoid updater permission issues, please move %@ to your Applications folder before updating.", placement.appName),
        [t("Okay"), t("Ignore")],
      );
      if (answer !== 1) return;
    }
    await api.selfUpdateInstall();
  }
</script>

<div class="backdrop">
  <div class="sheet" role="dialog" aria-modal="true" aria-label={title} style:width="{hasUpdate ? 600 : 500}px" style:height="{hasUpdate ? 350 : 200}px">
    <div class="header">
      <span class="version">{t("Installed: v%@", state.current)}</span>
      <span class={["title", { large: !hasUpdate }]}>{title}</span>
      <!-- Without any release, the Swift app showed "GitHub: v" with no number. -->
      <span class={["version", { hidden: !latest }]}>{latest ? t("GitHub: v%@", githubVersion) : ""}</span>
    </div>
    <div class="divider"></div>

    {#if hasUpdate}
      <div class="notes">
        {#if latest && latest.body}
          <ReleaseNotes body={latest.body} />
        {:else}
          <p class="none">{t("No release information")}</p>
        {/if}
      </div>
      <div class="progress">
        <div class="labels">
          <span>{state.progressText ? t(state.progressText) : ""}</span>
          <span class="monospaced-digits">{Math.round(state.progress * 100)}%</span>
        </div>
        <progress max="1" value={state.progress}></progress>
      </div>
    {:else}
      <p class="message">
        {state.unreachable ? t("Could not reach GitHub to check for updates.") : t("%@ is already on the latest release available", appName)}
      </p>
      <div class="divider"></div>
    {/if}

    <div class="buttons">
      {#if hasUpdate}
        {#if state.progress === 0}
          <button class="push" disabled={ignored || (state.force && !state.forceUpdate)} onclick={() => void update()} oncontextmenu={forceMenu}>
            {t("Update")}
          </button>
        {:else if state.progress === 1}
          <button class="push" onclick={() => void api.selfUpdateRelaunch()}>{t("Restart")}</button>
        {/if}
        <button class="push" onclick={close}>{t("Close")}</button>
      {:else}
        <button class="push" onclick={close} oncontextmenu={forceMenu}>{t("Close")}</button>
      {/if}
    </div>

    {#if hasUpdate && ignored}
      <p class="ignore">{t("Please ignore this testing release, it will be removed shortly")}</p>
    {/if}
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
    max-width: calc(100% - 40px);
    max-height: calc(100% - 64px);
    margin-top: var(--titlebar-height);
    display: flex;
    flex-direction: column;
    border-radius: 12px;
    background: color-mix(in srgb, var(--primary-bg) 92%, transparent);
    -webkit-backdrop-filter: blur(30px);
    backdrop-filter: blur(30px);
    box-shadow: 0 12px 40px rgb(0 0 0 / 0.35);
    overflow: hidden;
  }
  .header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 7px;
  }
  .version {
    padding: 5px;
    font-size: var(--font-title3);
    font-weight: 600;
    opacity: 0.5;
  }
  .hidden {
    visibility: hidden;
  }
  .title {
    padding: 7px 0;
    font-size: var(--font-title2);
    font-weight: 700;
    text-align: center;
  }
  .title.large {
    padding: 5px 0;
    font-size: var(--font-title);
  }
  .divider {
    height: 1px;
    flex: none;
    background: color-mix(in srgb, var(--primary-text) 10%, transparent);
  }
  .notes {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 16px;
  }
  .none {
    margin: 0;
    padding: 20px;
    text-align: center;
  }
  .message {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    margin: 0;
    padding: 0 20px;
    text-align: center;
  }
  .progress {
    padding: 0 16px;
  }
  .labels {
    display: flex;
    justify-content: space-between;
    font-size: var(--font-callout);
    margin-bottom: 4px;
  }
  progress {
    width: 100%;
    height: 6px;
    accent-color: var(--accent);
  }
  .buttons {
    display: flex;
    justify-content: center;
    gap: 10px;
    padding: 16px 0;
  }
  .push {
    padding: 3px 14px;
    border-radius: 6px;
    background: color-mix(in srgb, var(--primary-text) 10%, transparent);
  }
  .push:disabled {
    opacity: 0.4;
  }
  .ignore {
    margin: 0 0 16px;
    text-align: center;
    font-size: var(--font-callout);
    color: var(--secondary-text);
  }
</style>
