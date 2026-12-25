<!-- One folder of a tool (PathRowView of Views/DevelopmentView.swift): its box, outside of it
     the selection circle; the folder button, the path with arrows and what the folder holds,
     the size, Delete Folder and Delete Contents. -->
<script lang="ts">
  import Symbol from "../lib/Symbol.svelte";
  import CircleCheckbox from "../lib/CircleCheckbox.svelte";
  import { api, type DevKind } from "../lib/api";
  import { t } from "../lib/i18n.svelte";

  let {
    path,
    isFolder,
    kind,
    selected,
    sizeText,
    busy,
    ontoggle,
    ondelete,
  }: {
    path: string;
    isFolder: boolean;
    kind: DevKind;
    selected: boolean;
    sizeText: string;
    busy: boolean;
    ontoggle: () => void;
    /** Delete Folder (contents false) or Delete Contents. */
    ondelete: (contents: boolean) => void;
  } = $props();

  /** What the folder holds, with the signs of the orphaned files: what can go, what to check. */
  const holds = $derived(
    kind === "cache"
      ? { icon: "checkmark.seal.fill", text: t("Cache: made or downloaded again when needed") }
      : kind === "logs"
        ? { icon: "doc.text.fill", text: t("Logs") }
        : { icon: "exclamationmark.triangle.fill", text: t("Settings, programs or data: will not come back by themselves") },
  );

  /** `pathWithArrows`: the components with a chevron between them. */
  const components = $derived(path.split("/").filter((c) => c !== ""));
</script>

<div class="line">
  <CircleCheckbox checked={selected} label={path} ontoggle={ontoggle} />
  <div class="box">
    <button class="folder" title={path} aria-label={path} onclick={() => void api.openPath(path)}>
      <Symbol name="folder" size={13} />
    </button>
    <div class="texts">
      <span class="arrows" title={path}>
        {#each components as component, index (index)}
          <span class="component">{component}</span>
          {#if index < components.length - 1}
            <span class="chevron"><Symbol name="chevron.right" size={9} /></span>
          {/if}
        {/each}
      </span>
      <span class="kind {kind}">
        <Symbol name={holds.icon} size={10} />
        <span class="kind-text" title={holds.text}>{holds.text}</span>
      </span>
    </div>
    <span class="size">{sizeText}</span>
    <div class="buttons">
      <button class="red" disabled={busy} title={t("Delete the folder")} onclick={() => ondelete(false)}>{t("Delete Folder")}</button>
      <button class="red" disabled={busy || !isFolder} title={t("Delete all files within this folder")} onclick={() => ondelete(true)}>
        {t("Delete Contents")}
      </button>
    </div>
  </div>
</div>

<style>
  .line {
    display: flex;
    align-items: center;
    gap: 15px;
  }
  .box {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 16px;
    border-radius: 8px;
    background: var(--secondary-bg);
  }
  .folder {
    display: flex;
    color: var(--accent);
  }
  .texts {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 5px;
  }
  .kind {
    display: flex;
    align-items: center;
    gap: 5px;
    min-width: 0;
    color: var(--secondary-text);
  }
  .kind.cache {
    color: var(--green);
  }
  .kind.data {
    color: var(--orange);
  }
  .kind-text {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: var(--font-caption);
    color: var(--secondary-text);
  }
  .arrows {
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 4px;
    overflow: hidden;
    white-space: nowrap;
  }
  .component {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    flex-shrink: 1;
    font-weight: 600;
  }
  .chevron {
    display: flex;
    flex: none;
    color: var(--secondary-text);
  }
  .size {
    flex: none;
    color: var(--secondary-text);
  }
  .buttons {
    display: flex;
    gap: 10px;
  }
  .buttons button {
    font-size: var(--font-caption);
    white-space: nowrap;
  }
  .red {
    color: var(--red);
  }
  button:disabled {
    opacity: 0.5;
  }
</style>
