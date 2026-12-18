<!-- Settings › Update (port of Views/Settings/Update.swift with AlinFoundation's FrequencyView
     and RecentReleasesView): how often the app checks, the notes of its last 3 releases,
     Refresh, Announcement and Releases. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { getName } from "@tauri-apps/api/app";
  import Symbol from "../lib/Symbol.svelte";
  import { api } from "../lib/api";
  import { language, t } from "../lib/i18n.svelte";
  import ReleaseNotes from "../selfupdate/ReleaseNotes.svelte";
  import AnnouncementSheet from "../selfupdate/AnnouncementSheet.svelte";
  import { REPOSITORY, selfUpdate } from "../selfupdate/selfUpdate.svelte";
  import GroupBox from "./GroupBox.svelte";
  import PopUpButton from "./PopUpButton.svelte";

  let appName = $state("PwareCleaner");
  const info = $derived(selfUpdate.state);
  const FREQUENCIES = ["Never", "Daily", "Weekly", "Monthly"] as const;
  const nextCheck = $derived(
    info.nextCheck !== null && info.frequency !== "Never" && info.frequency !== "Daily"
      ? new Intl.DateTimeFormat(language(), { dateStyle: "short" }).format(new Date(info.nextCheck))
      : null,
  );

  onMount(() => {
    void getName().then((name) => (appName = name));
  });

  function closeAnnouncement() {
    selfUpdate.state.announcementSheet = false;
  }
</script>

<div class="tab">
  <GroupBox title={t("Update Frequency")}>
    <div class="frequency">
      <div class="text">
        <span>{t("%@ will check for updates", appName)}</span>
        {#if nextCheck}
          <span class="next">{t("Next update check: %@", nextCheck)}</span>
        {/if}
      </div>
      <PopUpButton
        value={info.frequency}
        label={t("Update Frequency")}
        plain
        options={FREQUENCIES.map((f) => ({ value: f, text: t(f) }))}
        onchange={(value) => void api.selfUpdateSetFrequency(value)}
      />
    </div>
  </GroupBox>

  <GroupBox title={t("Release Notes")}>
    <div class="releases">
      {#if info.releases.length > 0}
        <div class="scroll">
          {#each info.releases as release (release.id)}
            <div class="labeled-divider">
              <span class="line"></span>
              <span class="label">{release.tag}</span>
              <span class="line"></span>
            </div>
            <div class="body">
              <ReleaseNotes body={release.body} />
            </div>
          {/each}
        </div>
        <p class="footer">{t("Showing last 3 releases")}</p>
      {:else}
        <div class="empty">
          <p class="title">{t("No releases to display")}</p>
          {#if info.frequency === "Never"}
            <p class="hint">{t("Updater frequency is set to Never")}</p>
          {/if}
        </div>
      {/if}
    </div>
  </GroupBox>

  <div class="buttons">
    <button class="capsule" onclick={() => void api.selfUpdateCheck(true, true, false)}>
      <Symbol name="arrow.uturn.left.circle" />
      {t("Refresh")}
    </button>
    <button class="capsule" onclick={() => void api.selfUpdateAnnouncement()}>
      <Symbol name="star" />
      {t("Announcement")}
    </button>
    <button class="capsule" onclick={() => void api.openPath(`${REPOSITORY}/releases`)}>
      <Symbol name="link" />
      {t("Releases")}
    </button>
  </div>
</div>

{#if info.announcementSheet}
  <AnnouncementSheet onclose={closeAnnouncement} />
{/if}

<style>
  .tab {
    display: flex;
    flex-direction: column;
    gap: 20px;
  }
  .frequency {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .text {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 5px;
    padding-left: 2px;
    font-size: var(--font-callout);
  }
  .next {
    font-size: var(--font-footnote);
    opacity: 0.5;
  }
  .releases {
    height: 380px;
    display: flex;
    flex-direction: column;
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 16px;
  }
  .labeled-divider {
    display: flex;
    align-items: center;
  }
  .labeled-divider .line {
    flex: 1;
    height: 1px;
    background: currentColor;
    opacity: 0.2;
  }
  .labeled-divider .label {
    min-width: 80px;
    padding: 0 10px;
    text-align: center;
    text-transform: uppercase;
    font-size: var(--font-title2);
    opacity: 0.6;
  }
  .body {
    padding: 16px;
  }
  .footer {
    margin: 0;
    padding: 5px;
    text-align: center;
    font-size: var(--font-callout);
    opacity: 0.5;
  }
  .empty {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 4px;
  }
  .empty p {
    margin: 0;
  }
  .empty .title {
    font-size: var(--font-title);
  }
  .empty .hint {
    opacity: 0.5;
  }
  .buttons {
    display: flex;
    justify-content: center;
    gap: 20px;
  }
  .capsule {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 14px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--primary-text) 8%, transparent);
  }
</style>
