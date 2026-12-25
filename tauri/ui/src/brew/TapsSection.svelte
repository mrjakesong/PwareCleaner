<!-- The Taps section (TapManagementSection of Views/Brew/TapManagementSection.swift): the count
     of taps, Add Tap, and a row per tap. -->
<script lang="ts">
  import Symbol from "../lib/Symbol.svelte";
  import { t } from "../lib/i18n.svelte";
  import { pref } from "../lib/prefs.svelte";
  import { brew } from "./brewState.svelte";
  import TapRow from "./TapRow.svelte";
  import AddTapSheet from "./AddTapSheet.svelte";

  const scrollIndicators = pref("settings.interface.scrollIndicators");
  let adding = $state(false);
</script>

<div class="taps">
  <div class="header">
    <span class="caption monospaced-digits">{t("%lld taps", brew.taps.length)}</span>
    {#if brew.loadingTaps}<span class="caption">{t("Loading...")}</span>{/if}
    <span class="spacer"></span>
    <button class="capsule control-capsule accent" onclick={() => (adding = true)}>
      <Symbol name="plus" size={11} />
      {t("Add Tap")}
    </button>
  </div>

  {#if brew.loadingTaps && brew.taps.length === 0}
    <div class="empty">
      <span class="spinner" role="progressbar" aria-label={t("Loading taps...")}></span>
      <p class="title2">{t("Loading taps...")}</p>
    </div>
  {:else if brew.taps.length === 0}
    <div class="empty">
      <Symbol name="point.3.filled.connected.trianglepath.dotted" size={50} />
      <p class="title2">{t("No taps found")}</p>
      <p class="caption">{t("Add a tap to get started")}</p>
    </div>
  {:else}
    <div class={["scroll", { "no-indicators": !scrollIndicators.value }]}>
      {#each brew.taps as tap (tap.name)}
        <TapRow {tap} />
      {/each}
    </div>
  {/if}
</div>

{#if adding}
  <AddTapSheet onclose={() => (adding = false)} />
{/if}

<style>
  .taps {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .header {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 20px;
  }
  .caption {
    margin: 0;
    font-size: var(--font-caption);
    color: var(--secondary-text);
  }
  .spacer {
    flex: 1;
  }
  .capsule {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 12px;
    font-size: var(--font-callout);
  }
  .accent {
    color: var(--accent);
  }
  .empty {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    color: var(--secondary-text);
  }
  .title2 {
    margin: 0;
    font-size: var(--font-title2);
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
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 0 20px 20px;
  }
  .scroll.no-indicators {
    scrollbar-width: none;
  }
  .scroll.no-indicators::-webkit-scrollbar {
    display: none;
  }
</style>
