<!-- The announcement of this version (AlinFoundation's FeatureView): its features, then its
     warnings. Close marks it as seen. -->
<script lang="ts">
  import { closesOnEscape } from "../lib/escape";
  import { api } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import { selfUpdate } from "./selfUpdate.svelte";

  let { onclose = undefined }: { onclose?: (() => void) | undefined } = $props();

  const entry = $derived(selfUpdate.state.announcement);

  function close() {
    void api.selfUpdateAnnouncementViewed();
    onclose?.();
  }

  $effect(() => closesOnEscape(close));
</script>

<div class="backdrop">
  <div class="sheet" role="dialog" aria-modal="true" aria-label={t("Announcement")}>
    <h2>{t("Announcement")}</h2>
    <div class="divider"></div>
    <div class="scroll">
      {#if entry}
        <p class="version">v{entry.version}</p>
        <ul>
          {#each entry.features as feature, index (index)}
            <li><span>•</span><span>{t(feature)}</span></li>
          {/each}
        </ul>
        {#if entry.caveats.length > 0}
          <div class="divider spaced"></div>
          <p class="warnings">{t("⚠️ Warnings")}</p>
          <ul class="caveats">
            {#each entry.caveats as caveat, index (index)}
              <li><span>•</span><span>{caveat}</span></li>
            {/each}
          </ul>
        {/if}
      {:else}
        <p class="none">{t("No announcement available")}</p>
      {/if}
    </div>
    <div class="buttons">
      <button class="push" onclick={close}>{t("Close")}</button>
    </div>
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
    width: 540px;
    max-width: calc(100% - 40px);
    max-height: calc(100% - 64px);
    margin-top: var(--titlebar-height);
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 16px;
    border-radius: 12px;
    background: color-mix(in srgb, var(--primary-bg) 92%, transparent);
    -webkit-backdrop-filter: blur(30px);
    backdrop-filter: blur(30px);
    box-shadow: 0 12px 40px rgb(0 0 0 / 0.35);
  }
  h2 {
    margin: 0;
    text-align: center;
    font-size: var(--font-title);
    font-weight: 700;
  }
  .divider {
    height: 1px;
    flex: none;
    background: color-mix(in srgb, var(--primary-text) 10%, transparent);
  }
  .divider.spaced {
    margin: 10px 0;
  }
  .scroll {
    max-height: 400px;
    overflow-y: auto;
    padding: 16px;
  }
  .version,
  .warnings {
    margin: 0 0 10px;
    font-weight: 600;
  }
  .warnings {
    color: var(--orange);
  }
  ul {
    list-style: none;
    margin: 0 0 10px;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  li {
    display: flex;
    gap: 8px;
  }
  .caveats {
    color: var(--secondary-text);
  }
  .none {
    margin: 0;
    color: var(--secondary-text);
  }
  .buttons {
    display: flex;
    justify-content: center;
    padding: 6px 0;
  }
  .push {
    padding: 3px 14px;
    border-radius: 6px;
    background: color-mix(in srgb, var(--primary-text) 10%, transparent);
  }
</style>
