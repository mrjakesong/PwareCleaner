<!-- Settings › About: the app, its version and build, its author, where to report a bug and
     its source code, and Reset / Export / Import of the settings. -->
<script lang="ts">
  import { onMount } from "svelte";
  import Symbol from "../lib/Symbol.svelte";
  import { api, iconURL, type AboutInfo } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import GroupBox from "./GroupBox.svelte";

  const REPOSITORY = "https://github.com/mrjakesong/PwareCleaner";
  const AUTHOR = "Jake Song";

  let info = $state<AboutInfo | null>(null);
  let busy = $state(false);

  async function run(work: () => Promise<unknown>) {
    busy = true;
    try {
      await work();
    } catch (error) {
      await api.showAlert("warning", t("Error"), String(error), [t("OK")]);
    } finally {
      busy = false;
    }
  }

  onMount(() => {
    void api.aboutInfo().then((i) => (info = i));
  });
</script>

<div class="tab">
  {#if info}
    <div class="app">
      <img src={iconURL(info.bundlePath, 128)} alt="" width="128" height="128" />
      <h1>{info.name}</h1>
      <div class="version">
        <span>{t("Version %@", info.version)}</span>
        <span class="footnote">{t("(Build %@)", info.build)}</span>
      </div>
      <span class="footnote">{t("Made with ❤️ by %@", AUTHOR)}</span>
    </div>
  {/if}

  <div class="groups">
    <GroupBox>
      {#snippet header()}<span class="title">{t("Support")}</span>{/snippet}
      <div class="row">
        <span class="icon"><Symbol name="ant" size={20} /></span>
        <span class="title3">{t("Submit a bug or feature request")}</span>
        <span class="spacer"></span>
        <button class="capsule" onclick={() => void api.openPath(`${REPOSITORY}/issues/new/choose`)}>{t("View")}</button>
      </div>
      <div class="divider-row"></div>
      <div class="row">
        <span class="icon"><Symbol name="chevron.left.forwardslash.chevron.right" size={20} /></span>
        <span class="title3">{t("Source code")}</span>
        <span class="spacer"></span>
        <button class="capsule" onclick={() => void api.openPath(REPOSITORY)}>{t("View")}</button>
      </div>
    </GroupBox>

    <!-- SettingsControlButtonGroup: the gear turns while the settings are reset. -->
    <div class="controls">
      <div class="capsule group">
        <span class={["gear", { turning: busy }]}><Symbol name="gear" size={20} /></span>
        <button disabled={busy} onclick={() => void run(api.resetSettings)}>{t("Reset").toUpperCase()}</button>
        <span class="divider"></span>
        <button disabled={busy} onclick={() => void run(api.exportSettings)}>{t("Export").toUpperCase()}</button>
        <span class="divider"></span>
        <button disabled={busy} onclick={() => void run(api.importSettings)}>{t("Import").toUpperCase()}</button>
      </div>
    </div>
  </div>
</div>

<style>
  .tab {
    display: flex;
    flex-direction: column;
    align-items: center;
  }
  .app {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    padding: 50px 0;
  }
  h1 {
    margin: 0;
    font-size: 22px;
    font-weight: 700;
  }
  .version {
    display: flex;
    align-items: baseline;
    gap: 8px;
  }
  .footnote {
    font-size: var(--font-footnote);
  }
  .groups {
    display: flex;
    flex-direction: column;
    gap: 20px;
    width: 100%;
  }
  .title {
    font-size: 22px;
  }
  .row {
    display: flex;
    align-items: center;
  }
  /* One column for the icons, so that the titles start at the same place. */
  .icon {
    display: flex;
    justify-content: center;
    width: 24px;
    margin-right: 16px;
  }
  .divider-row {
    height: 1px;
    margin: 10px 0;
    background: color-mix(in srgb, var(--primary-text) 12%, transparent);
  }
  .title3 {
    font-size: 15px;
  }
  .spacer {
    flex: 1;
  }
  .capsule {
    padding: 8px 14px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--primary-text) 8%, transparent);
    color: var(--accent);
    font-size: var(--font-caption);
  }
  .controls {
    display: flex;
    justify-content: center;
  }
  .group {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .group button {
    color: var(--accent);
    font-weight: 700;
  }
  .group button:disabled {
    opacity: 0.5;
  }
  .gear {
    display: flex;
    color: var(--accent);
  }
  .gear.turning {
    animation: turn 1s linear infinite;
  }
  @keyframes turn {
    to {
      transform: rotate(360deg);
    }
  }
  .divider {
    width: 1px;
    height: 10px;
    background: color-mix(in srgb, var(--primary-text) 25%, transparent);
  }
</style>
