<!-- The Workspace Storage Cleaner of VS Code and Cursor (WorkspaceStorageCleanerView of
     Views/DevelopmentView.swift): Scan finds the workspace storages whose project folder is
     gone; Delete, Delete All, Cancel. -->
<script lang="ts">
  import Symbol from "../lib/Symbol.svelte";
  import MiddleText from "../lib/MiddleText.svelte";
  import { api, type Workspace } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import { showFailure } from "../lib/failure";
  import { confirmedRemoval, showRemovalFailure } from "../lib/removal";
  import { updateUndoItems } from "../appMenu";

  let { ide, scrollIndicators }: { ide: string; scrollIndicators: boolean } = $props();

  let workspaces = $state<Workspace[]>([]);
  let scanning = $state(false);
  let scanned = $state(false);
  let sizeTexts = $state(new Map<number, string>());

  $effect(() => {
    const wanted = [...new Set(workspaces.map((w) => w.size))].filter((s) => !sizeTexts.has(s));
    if (wanted.length === 0) return;
    api
      .formatSizes(wanted)
      .then((texts) => {
        const next = new Map(sizeTexts);
        wanted.forEach((size, index) => next.set(size, texts[index] ?? ""));
        sizeTexts = next;
      })
      .catch(() => {});
  });

  async function scan() {
    scanning = true;
    workspaces = [];
    try {
      workspaces = await api.workspaceOrphans(ide);
      scanned = true;
    } catch (error) {
      await showFailure(error);
    } finally {
      scanning = false;
    }
  }

  async function remove(list: Workspace[]) {
    if (!(await confirmedRemoval())) return;
    const result = await api.removeWorkspaces(
      ide,
      list.map((w) => w.path),
    );
    void updateUndoItems();
    const gone = new Set(result.gone);
    workspaces = workspaces.filter((w) => !gone.has(w.path));
    if (result.error) await showRemovalFailure(list.map((w) => w.name));
  }

  function cancel() {
    workspaces = [];
    scanned = false;
    scanning = false;
  }
</script>

<div class="cleaner">
  <div class="header">
    <span class="icon"><Symbol name="macwindow" size={20} /></span>
    <div class="titles">
      <span class="headline">{t("Workspace Storage Cleaner")}</span>
      <span class="caption">{t("Remove workspace storage for deleted project folders")}</span>
    </div>
    <span class="spacer"></span>
    <button class="capsule control-capsule" disabled={scanning} onclick={() => void scan()}>
      {#if scanning}
        <span class="spinner" role="progressbar"></span>
      {:else}
        <Symbol name="magnifyingglass" size={11} />
      {/if}
      {scanning ? t("Scanning...") : t("Scan")}
    </button>
  </div>

  {#if workspaces.length > 0}
    <div class="divider"></div>
    <span class="caption strong monospaced-digits">{t("%lld orphaned workspaces found", workspaces.length)}</span>
    <div class={["list", { "no-indicators": !scrollIndicators }]}>
      {#each workspaces as workspace (workspace.path)}
        <div class="workspace">
          <div class="names">
            <span class="name"><MiddleText text={workspace.name} /></span>
            <span class="caption"><MiddleText text={workspace.folderPath} /></span>
          </div>
          <span class="caption">{sizeTexts.get(workspace.size) ?? ""}</span>
          <button class="red small" onclick={() => void remove([workspace])}>{t("Delete")}</button>
        </div>
      {/each}
    </div>
    <div class="bottom">
      <button class="capsule control-capsule" disabled={scanning} onclick={() => void remove(workspaces)}>{t("Delete All")}</button>
      <button class="capsule control-capsule" disabled={scanning} onclick={cancel}>{t("Cancel")}</button>
    </div>
  {:else if scanned}
    <span class="caption italic">{t("No orphaned workspaces found")}</span>
  {/if}
</div>

<style>
  .cleaner {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 16px;
    border-radius: 10px;
    background: var(--secondary-bg);
    margin-bottom: 10px;
  }
  .header {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .icon {
    display: flex;
    color: var(--accent);
  }
  .titles {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .headline {
    font-weight: 600;
  }
  .caption {
    font-size: var(--font-caption);
    color: var(--secondary-text);
    min-width: 0;
  }
  .strong {
    font-weight: 600;
  }
  .italic {
    font-style: italic;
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
  .divider {
    height: 1px;
    background: color-mix(in srgb, var(--primary-text) 10%, transparent);
  }
  .list {
    max-height: 200px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .list.no-indicators {
    scrollbar-width: none;
  }
  .list.no-indicators::-webkit-scrollbar {
    display: none;
  }
  .workspace {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 8px;
    border-radius: 6px;
    background: color-mix(in srgb, var(--primary-text) 5%, transparent);
  }
  .names {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .name {
    font-size: var(--font-callout);
    min-width: 0;
  }
  .red {
    color: var(--red);
  }
  .small {
    font-size: var(--font-caption);
  }
  .bottom {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
  button:disabled {
    opacity: 0.5;
  }
  .spinner {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    border: 2px solid color-mix(in srgb, var(--primary-text) 15%, transparent);
    border-top-color: var(--secondary-text);
    animation: spin 0.9s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
