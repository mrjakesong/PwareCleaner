<!-- What the Apps page shows when no app is open (port of MountedVolumeView in
     Views/MainWindow.swift): the greeting, the disks in a 3D stack, and a hint. -->
<script lang="ts">
  import Symbol from "../lib/Symbol.svelte";
  import { api, type Volume } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import { getPref, pref } from "../lib/prefs.svelte";
  import { appState, loadVolumes } from "../state.svelte";
  import ProfileMenuView from "./ProfileMenuView.svelte";
  import VolumeItemView from "./VolumeItemView.svelte";

  const dragTutorialShown = pref("settings.tutorial.dragToExpandShown");
  let selected = $state(0);

  $effect(() => {
    if (appState.volumes === null) void loadVolumes();
  });

  async function eject(volume: Volume) {
    const index = appState.volumes?.findIndex((v) => v.path === volume.path) ?? -1;
    if (!(await api.ejectVolume(volume.path))) return;
    await loadVolumes();
    const count = appState.volumes?.length ?? 0;
    if (index >= 0 && count > 0) selected = Math.min(index, count - 1);
  }
</script>

<div class="view">
  {#if getPref("settings.interface.greetingEnabled")}
    <ProfileMenuView />
  {/if}
  <div class="stack">
    {#if appState.volumes && appState.volumes.length > 0}
      {#each appState.volumes as volume, index (volume.path)}
        {@const offset = index - selected}
        {#if Math.abs(offset) <= 1}
          <button
            class="tile"
            class:center={offset === 0}
            style:transform={offset === 0
              ? "none"
              : `translateY(${offset * 100}px) perspective(700px) rotateX(${offset > 0 ? -35 : 35}deg) scale(0.95)`}
            style:z-index={10 - Math.abs(offset)}
            onclick={() => (selected = index)}
            tabindex={offset === 0 ? -1 : 0}
          >
            <VolumeItemView {volume} center={offset === 0} oneject={eject} />
          </button>
        {/if}
      {/each}
    {:else}
      <span class="spinner" aria-label="…"></span>
    {/if}
  </div>
  <div class="bottom">
    {#if dragTutorialShown.value}
      <button class="tutorial" onclick={() => (dragTutorialShown.value = false)}>
        <Symbol name="arrowshape.left.fill" size={10} />
        {t("Drag to expand into grid mode")}
      </button>
    {:else}
      <span class="hint">{t("Select an app from the sidebar to begin")}</span>
    {/if}
  </div>
</div>

<style>
  .view {
    position: relative;
    height: 100%;
    display: flex;
    flex-direction: column;
    padding: 16px;
  }
  .stack {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    pointer-events: none;
  }
  .tile {
    position: absolute;
    display: flex;
    justify-content: center;
    opacity: 0.5;
    pointer-events: auto;
    text-align: left;
    transition:
      transform 0.4s cubic-bezier(0.34, 1.3, 0.64, 1),
      opacity 0.4s var(--ease);
  }
  .tile.center {
    opacity: 1;
    filter: drop-shadow(0 5px 10px rgb(0 0 0 / 0.3));
  }
  .tile:not(.center):hover {
    transform: scale(1.01);
  }
  .bottom {
    margin-top: auto;
    display: flex;
    justify-content: center;
    position: relative;
  }
  .tutorial {
    margin-right: auto;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 8px;
    font-size: var(--font-caption);
    color: var(--accent);
    background: var(--secondary-bg);
    border: 1px solid color-mix(in srgb, var(--accent) 50%, transparent);
    border-radius: 6px;
  }
  .hint {
    font-size: var(--font-caption);
    color: var(--secondary-text);
  }
  .spinner {
    width: 16px;
    height: 16px;
    border-radius: 50%;
    border: 2px solid color-mix(in srgb, var(--secondary-text) 30%, transparent);
    border-top-color: var(--secondary-text);
    animation: spin 0.8s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
