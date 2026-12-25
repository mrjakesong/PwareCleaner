<!-- Settings › Folders (port of Views/Settings/Folders.swift): the folders searched for apps,
     and the paths or keywords left out of the orphaned files search and of the files of apps.
     Folders and files can be dropped on either list. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import Symbol from "../lib/Symbol.svelte";
  import { api, type FolderSettings } from "../lib/api";
  import { showFailure } from "../lib/failure";
  import { t } from "../lib/i18n.svelte";
  import { pref } from "../lib/prefs.svelte";
  import GroupBox from "./GroupBox.svelte";

  const locked = pref("settings.folders.defaultPathsLocked");

  let folders = $state<FolderSettings>({ appFolders: [], defaultFolders: [], orphanExclusions: [], appExclusions: [] });
  let keyword = $state("");
  let appList: HTMLDivElement | undefined = $state();
  let exclusionList: HTMLDivElement | undefined = $state();
  let dropTarget = $state<"apps" | "exclusions" | null>(null);

  const appFolders = $derived([...folders.appFolders].sort());
  const exclusions = $derived([...new Set([...folders.orphanExclusions, ...folders.appExclusions])].sort());
  const lockHelp = $derived(locked.value ? t("Unlock to remove default paths") : t("Lock to restore default paths"));
  const isLockedDefault = (path: string) => locked.value && folders.defaultFolders.includes(path);

  /** Sets the lists from an answer of the Rust side; an error is shown. */
  function apply(request: Promise<FolderSettings>) {
    request.then((f) => (folders = f)).catch(showFailure);
  }

  async function toggleLock() {
    const next = !locked.value;
    apply(api.setDefaultFoldersLocked(next));
    if (!next) {
      await api.showAlert(
        "warning",
        t("Default Paths Unlocked"),
        t("You can now remove the default application paths.\n\nWarning: If all paths are removed, no applications will be found during scans."),
        [t("OK")],
      );
    }
  }

  function addKeyword() {
    if (!keyword.trim()) return;
    apply(api.addExclusionKeyword(keyword));
    keyword = "";
  }

  /** The list under a point of the window (the drop position is in physical pixels). */
  function listAt(x: number, y: number): "apps" | "exclusions" | null {
    const element = document.elementFromPoint(x / devicePixelRatio, y / devicePixelRatio);
    if (element && appList?.contains(element)) return "apps";
    if (element && exclusionList?.contains(element)) return "exclusions";
    return null;
  }

  onMount(() => {
    apply(api.folderSettings());
    const listening = getCurrentWebview().onDragDropEvent((event) => {
      const payload = event.payload;
      if (payload.type === "leave") {
        dropTarget = null;
      } else if (payload.type === "enter" || payload.type === "over") {
        dropTarget = listAt(payload.position.x, payload.position.y);
      } else if (payload.type === "drop") {
        const target = listAt(payload.position.x, payload.position.y);
        dropTarget = null;
        if (target === "apps") apply(api.dropAppFolders(payload.paths));
        else if (target === "exclusions") apply(api.dropExclusions(payload.paths));
      }
    });
    return () => void listening.then((stop) => stop());
  });
</script>

<div class="tab">
  <GroupBox title={t("Search these folders for applications")}>
    <div class="list" class:target={dropTarget === "apps"} bind:this={appList}>
      <div class="row header">
        <span class="caption">{t("Application Folder")}</span>
      </div>
      <div class="divider"></div>
      {#each appFolders as path, index (path)}
        <div class="row">
          <span class="path" title={path}>{path}</span>
          <span class="spacer"></span>
          <button
            class="remove"
            disabled={isLockedDefault(path)}
            onclick={() => apply(api.removeAppFolder(path))}
            aria-label={t("Remove folder")}
            title={t("Remove folder")}
          >
            <Symbol name="xmark.circle.fill" size={14} />
          </button>
        </div>
        {#if index < appFolders.length - 1}<div class="divider"></div>{/if}
      {/each}
    </div>
    <div class="footer">
      <span class="secondary">{t("Drop folders above or click to add")}</span>
      <button class="icon" onclick={() => apply(api.chooseAppFolder(t("Choose a folder")))} aria-label={t("Add folder")} title={t("Add folder")}>
        <Symbol name="plus.circle" size={16} />
      </button>
      <button class="icon" onclick={() => void toggleLock()} aria-label={lockHelp} title={lockHelp}>
        <Symbol name={locked.value ? "lock.fill" : "lock.open.fill"} size={16} />
      </button>
    </div>
  </GroupBox>

  <GroupBox title={t("Exclude these files and folders")}>
    <div class="list" class:target={dropTarget === "exclusions"} bind:this={exclusionList}>
      {#if exclusions.length === 0}
        <div class="row"><span class="secondary callout">{t("No files or folders added")}</span></div>
      {:else}
        <div class="row header">
          <span class="caption">{t("Path / Keyword")}</span>
          <span class="spacer"></span>
          <span class="caption column">{t("Orphans")}</span>
          <span class="caption column">{t("Apps")}</span>
          <span class="remove-space"></span>
        </div>
        <div class="divider"></div>
      {/if}
      {#each exclusions as path, index (path)}
        {@const orphans = folders.orphanExclusions.includes(path)}
        {@const apps = folders.appExclusions.includes(path)}
        <div class="row">
          <span class="path" title={path}>{path}</span>
          <span class="spacer"></span>
          <span class="column">
            <button
              class="switch"
              class:on={orphans}
              role="switch"
              aria-checked={orphans}
              aria-label={t("Exclude from orphaned file search")}
              title={t("Exclude from orphaned file search")}
              onclick={() => apply(api.setExclusion(path, true, !orphans))}
            ><span class="knob"></span></button>
          </span>
          <span class="column">
            <button
              class="switch"
              class:on={apps}
              role="switch"
              aria-checked={apps}
              aria-label={t("Exclude from app file search")}
              title={t("Exclude from app file search")}
              onclick={() => apply(api.setExclusion(path, false, !apps))}
            ><span class="knob"></span></button>
          </span>
          <button
            class="remove"
            onclick={() => apply(api.removeExclusion(path))}
            aria-label={t("Remove from both lists")}
            title={t("Remove from both lists")}
          >
            <Symbol name="xmark.circle.fill" size={14} />
          </button>
        </div>
        {#if index < exclusions.length - 1}<div class="divider"></div>{/if}
      {/each}
    </div>
    <input
      class="keyword"
      type="text"
      bind:value={keyword}
      placeholder={t("Type a keyword to exclude, Enter ↵ to save")}
      aria-label={t("Type a keyword to exclude, Enter ↵ to save")}
      spellcheck="false"
      onkeydown={(event) => event.key === "Enter" && addKeyword()}
    />
    <div class="footer">
      <span class="secondary">{t("Drop files or folders above or click to add")}</span>
      <button
        class="icon"
        onclick={() => apply(api.chooseExclusions(t("Choose files or folders")))}
        aria-label={t("Add file/folder")}
        title={t("Add file/folder")}
      >
        <Symbol name="plus.circle" size={16} />
      </button>
      <button class="icon" onclick={() => apply(api.removeAllExclusions())} aria-label={t("Remove all files/folders")} title={t("Remove all files/folders")}>
        <Symbol name="trash" size={16} />
      </button>
    </div>
  </GroupBox>
</div>

<style>
  .tab {
    display: flex;
    flex-direction: column;
    gap: 20px;
  }
  .list {
    display: flex;
    flex-direction: column;
    gap: 5px;
    height: 200px;
    overflow-y: auto;
    border-radius: 10px;
  }
  .list.target {
    box-shadow: inset 0 0 0 2px var(--accent);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 26px;
  }
  .header {
    min-height: 0;
  }
  .caption {
    padding: 5px;
    font-size: var(--font-caption);
    color: var(--secondary-text);
  }
  .column {
    display: flex;
    justify-content: center;
    width: 80px;
    flex: none;
    text-align: center;
  }
  .remove-space {
    width: 24px;
    flex: none;
  }
  .path {
    min-width: 0;
    padding: 5px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: var(--font-callout);
  }
  .spacer {
    flex: 1;
  }
  .divider {
    height: 1px;
    flex: none;
    background: color-mix(in srgb, var(--primary-text) 10%, transparent);
  }
  .remove {
    display: flex;
    justify-content: center;
    width: 24px;
    flex: none;
    color: var(--secondary-text);
  }
  .remove:disabled {
    opacity: 0.3;
  }
  .footer {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    margin-top: 8px;
  }
  .secondary {
    color: var(--secondary-text);
  }
  .callout {
    padding: 5px;
    font-size: var(--font-callout);
  }
  .icon {
    display: flex;
    color: var(--secondary-text);
  }
  .keyword {
    margin: 8px 20px 0;
    padding: 6px 8px;
    border-radius: 6px;
    border: 1px solid color-mix(in srgb, var(--primary-text) 20%, transparent);
    background: var(--primary-bg);
    color: var(--primary-text);
    -webkit-user-select: text;
    user-select: text;
  }
  /* A mini switch (`.toggleStyle(.switch).controlSize(.mini)`). */
  .switch {
    position: relative;
    width: 26px;
    height: 15px;
    border-radius: 8px;
    background: color-mix(in srgb, var(--primary-text) 15%, transparent);
    transition: background 0.2s var(--ease);
  }
  .switch.on {
    background: var(--accent);
  }
  .switch .knob {
    position: absolute;
    top: 1px;
    left: 1px;
    width: 13px;
    height: 13px;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 0.5px 1.5px rgb(0 0 0 / 0.3);
    transition: transform 0.2s var(--ease);
  }
  .switch.on .knob {
    transform: translateX(11px);
  }
</style>
