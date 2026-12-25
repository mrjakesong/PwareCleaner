<!-- One disk of the start view: name, place, free and purgeable space, usage bar
     (VolumeItemView in Views/MainWindow.swift). -->
<script lang="ts">
  import Symbol from "../lib/Symbol.svelte";
  import { api, iconURL, type Volume } from "../lib/api";
  import { format, t } from "../lib/i18n.svelte";
  import { getPref } from "../lib/prefs.svelte";
  import { appState } from "../state.svelte";

  let { volume, center, oneject }: { volume: Volume; center: boolean; oneject: (v: Volume) => void } = $props();

  let used = $state(0);
  let purgeable = $state(0);
  let hoverUsed = $state(false);
  let hoverPurgeable = $state(false);
  let hoverAvailable = $state(false);

  const percentUsed = $derived((volume.usedSpace / volume.totalSpace) * 100);
  const purgeableHelp = $derived(
    t("Purgeable space refers to the System Data taken up by macOS. This cannot be manually freed and is automatically managed by your system."),
  );

  $effect(() => {
    const done = appState.animatedVolumes.includes(volume.path);
    if (!center && !done) {
      used = 0;
      purgeable = 0;
      return;
    }
    if (done || !getPref("settings.interface.animationEnabled")) {
      purgeable = volume.usedSpace + volume.purgeableSpace;
      used = volume.usedSpace;
      if (!done) appState.animatedVolumes = [...appState.animatedVolumes, volume.path];
      return;
    }
    used = 0;
    purgeable = 0;
    const first = setTimeout(() => (purgeable = volume.usedSpace + volume.purgeableSpace), 100);
    const second = setTimeout(() => {
      used = volume.usedSpace;
      appState.animatedVolumes = [...appState.animatedVolumes, volume.path];
    }, 500);
    return () => {
      clearTimeout(first);
      clearTimeout(second);
    };
  });
</script>

<div class={["card", { disabled: !center }]}>
  <div class="top">
    <img class="icon" src={iconURL(volume.path, 70)} alt="" draggable="false" />
    <div class="facts">
      <div class="title-line">
        <button class="name" onclick={() => api.openStorageSettings()}>{volume.name}</button>
        {#if volume.isExternal}
          <button class="eject" onclick={() => oneject(volume)} aria-label={t("Eject")} title={t("Eject")}>
            <Symbol name="eject" size={15} />
          </button>
        {/if}
        <span class="spacer"></span>
        <span class="percent">{format(t("%.0f%% full"), [percentUsed])}</span>
      </div>
      <div class="fact"><span class="label">{t("Location:")}</span><span class="value">{volume.path}</span></div>
      <div class="fact">
        <span class="label">{t("Available:")}</span>
        <span class={["value", { green: hoverAvailable }]}>{volume.availableText}</span>
      </div>
      {#if volume.purgeableSpace > 0}
        <div class="fact" title={purgeableHelp}>
          <span class="label">{t("Purgeable:")}</span>
          <span class={["value", { accent: hoverPurgeable }]}>{volume.purgeableText}</span>
        </div>
      {/if}
    </div>
  </div>
  <div class="bar-line">
    <span class={["end", { accent: hoverUsed }]}>{volume.usedText}</span>
    <div class="bar">
      <div class="fill purgeable" style:width="{(purgeable / volume.totalSpace) * 100}%" title={purgeableHelp}></div>
      <div class="fill used" style:width="{(used / volume.totalSpace) * 100}%"></div>
      <div class="hover-zones">
        <span
          role="presentation"
          style:width="{(volume.usedSpace / volume.totalSpace) * 100}%"
          onmouseenter={() => (hoverUsed = true)}
          onmouseleave={() => (hoverUsed = false)}
        ></span>
        <span
          role="presentation"
          style:width="{(volume.purgeableSpace / volume.totalSpace) * 100}%"
          onmouseenter={() => (hoverPurgeable = true)}
          onmouseleave={() => (hoverPurgeable = false)}
        ></span>
        <span
          role="presentation"
          class="rest"
          onmouseenter={() => (hoverAvailable = true)}
          onmouseleave={() => (hoverAvailable = false)}
        ></span>
      </div>
    </div>
    <span class="end">{volume.totalText}</span>
  </div>
</div>

<style>
  .card {
    display: flex;
    flex-direction: column;
    gap: 20px;
    width: 500px;
    max-width: 100%;
    padding: 16px;
    border-radius: 12px;
    background: var(--secondary-bg);
  }
  .card.disabled {
    pointer-events: none;
  }
  .top {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .icon {
    height: 70px;
    width: 70px;
    object-fit: contain;
    transform: translateY(4px);
  }
  .facts {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .title-line {
    display: flex;
    align-items: center;
    gap: 8px;
    padding-bottom: 4px;
  }
  .name {
    font-size: var(--font-title);
    font-weight: 700;
    color: var(--primary-text);
    cursor: pointer;
  }
  .name:hover {
    text-decoration: underline;
  }
  .eject {
    display: flex;
    color: var(--secondary-text);
  }
  .spacer {
    flex: 1;
  }
  .percent {
    font-size: var(--font-caption);
    color: var(--secondary-text);
    transform: translateY(-5px);
  }
  .fact {
    display: flex;
    align-items: baseline;
    gap: 8px;
  }
  .label {
    font-size: var(--font-caption);
    color: var(--secondary-text);
  }
  .value {
    font-size: var(--font-subheadline);
    color: var(--primary-text);
    transition: color 0.2s var(--ease);
  }
  .green {
    color: #34c759;
  }
  .accent {
    color: var(--accent) !important;
  }
  .bar-line {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 10px;
  }
  .end {
    font-size: var(--font-caption);
    color: var(--secondary-text);
    transform: translateY(-1px);
    white-space: nowrap;
  }
  .bar {
    position: relative;
    flex: 1;
    height: 100%;
    border-radius: 5px;
    background: var(--primary-bg);
  }
  .fill {
    position: absolute;
    left: 0;
    top: 0;
    bottom: 0;
    border-radius: 5px;
    background: var(--accent);
    background-clip: content-box;
    padding: 3px;
    transition: width 0.7s cubic-bezier(0.34, 1.4, 0.64, 1);
  }
  .purgeable {
    filter: brightness(0.7) saturate(0.5);
  }
  .hover-zones {
    position: absolute;
    inset: 0;
    display: flex;
  }
  .rest {
    flex: 1;
  }
</style>
