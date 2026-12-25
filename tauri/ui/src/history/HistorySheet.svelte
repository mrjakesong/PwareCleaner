<!-- The Delete History sheet (port of Views/DeleteHistoryView.swift): the last removals, each
     ticked to be put back where it was. -->
<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import CircleCheckbox from "../lib/CircleCheckbox.svelte";
  import StandardSheet from "../lib/StandardSheet.svelte";
  import Symbol from "../lib/Symbol.svelte";
  import { api, type HistoryRow } from "../lib/api";
  import { language, t } from "../lib/i18n.svelte";
  import { updateUndoItems } from "../appMenu";
  import { relativeTime } from "../files/fileList";
  import { afterRestore, appState } from "../state.svelte";

  let records = $state<HistoryRow[]>([]);
  let selected = $state(new Set<string>());
  let restoring = $state(false);
  let now = $state(Date.now());
  let timer: ReturnType<typeof setInterval> | undefined;

  /** The removals that can be put back: their files are still in the Trash. */
  const restorable = $derived(records.filter((r) => r.valid));
  const allSelected = $derived(restorable.length > 0 && restorable.every((r) => selected.has(r.id)));

  async function load() {
    records = await api.historyRecords().catch(() => records);
    selected = new Set(restorable.filter((r) => selected.has(r.id)).map((r) => r.id));
  }

  onMount(() => {
    void load();
    timer = setInterval(() => (now = Date.now()), 1000);
  });
  onDestroy(() => clearInterval(timer));

  const close = () => (appState.showDeleteHistory = false);

  function toggle(id: string) {
    const next = new Set(selected);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    selected = next;
  }

  function toggleAll() {
    selected = allSelected ? new Set() : new Set(restorable.map((r) => r.id));
  }

  async function restore() {
    restoring = true;
    let failure: string | null = null;
    try {
      await api.restoreHistory([...selected]);
    } catch (error) {
      failure = String(error);
    }
    restoring = false;
    // What was put back leaves the list; after a failure, the rest stays ticked.
    await load();
    afterRestore();
    void updateUndoItems();
    if (failure !== null) await api.showAlert("critical", t("Action Failed"), failure, [t("Okay")]);
    // Closed once nothing remains.
    if (records.length === 0) close();
  }
</script>

<StandardSheet title={t("Delete History")} width={700} height={500} onclose={close} closable={!restoring}>
  {#snippet content()}
    {#if records.length === 0}
      <div class="empty">
        <p class="title2">{t("No delete history")}</p>
        <p class="caption">{t("Deleted files will appear here")}</p>
      </div>
    {:else}
      <div class="list-area">
        <p class="caption info">{t("Restore previously deleted files from trash (last 10 operations)")}</p>
        <div class="records">
          {#each records as record, index (record.id)}
            <div class={["record", { selected: selected.has(record.id) }]}>
              <span class={{ disabled: !record.valid }}>
                <CircleCheckbox checked={selected.has(record.id)} label={record.appName} ontoggle={() => record.valid && toggle(record.id)} />
              </span>
              <div class="text">
                <div class="line">
                  <span class={["name", { invalid: !record.valid }]}>{record.appName}</span>
                  <span class="caption">{relativeTime(record.timestamp * 1000, now, language())}</span>
                </div>
                <div class="line start">
                  <span class="caption">{t("%lld files", record.fileCount)}</span>
                  {#if !record.valid}
                    <span class="caption">•</span>
                    <span class="caption gone">{t("Files no longer in trash")}</span>
                  {/if}
                </div>
              </div>
            </div>
            {#if index < records.length - 1}<div class="divider"></div>{/if}
          {/each}
        </div>
      </div>
    {/if}
  {/snippet}
  {#snippet selectionControls()}
    {#if records.length > 0}
      <button class="capsule accent" onclick={toggleAll} disabled={restoring || restorable.length === 0}>
        {allSelected ? t("Deselect All") : t("Select All")}
      </button>
    {/if}
  {/snippet}
  {#snippet actionButtons()}
    <div class="actions control-capsule">
      <button class="accent" onclick={close} disabled={restoring}>{t("Cancel")}</button>
      {#if selected.size > 0}
        <span class="separator"></span>
        <button class="accent" onclick={() => void restore()} disabled={restoring}>
          {#if restoring}
            <span class="spinner" aria-hidden="true"></span>
            {t("Restoring...")}
          {:else}
            <Symbol name="arrow.uturn.backward" size={12} />
            {t("Restore %lld", selected.size)}
          {/if}
        </button>
      {/if}
    </div>
  {/snippet}
</StandardSheet>

<style>
  .empty {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    color: var(--secondary-text);
  }
  p {
    margin: 0;
  }
  .title2 {
    font-size: var(--font-title2);
  }
  .caption {
    font-size: var(--font-caption);
    color: var(--secondary-text);
  }
  .list-area {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .info {
    padding-bottom: 5px;
  }
  .records {
    overflow-y: auto;
    border-radius: 8px;
    background: var(--secondary-bg);
  }
  .record {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px;
  }
  .record.selected {
    background: color-mix(in srgb, var(--accent) 10%, transparent);
  }
  .disabled {
    opacity: 0.4;
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .line {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 6px;
  }
  .line.start {
    justify-content: flex-start;
  }
  .name {
    font-size: var(--font-body);
    font-weight: 600;
  }
  .name.invalid {
    color: color-mix(in srgb, var(--secondary-text) 50%, transparent);
  }
  .gone {
    color: var(--orange);
  }
  .divider {
    height: 1px;
    background: color-mix(in srgb, var(--primary-text) 10%, transparent);
  }
  .accent {
    color: var(--accent);
  }
  .capsule {
    padding: 8px 14px;
  }
  .actions {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 14px;
  }
  .actions button {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  button:disabled {
    opacity: 0.5;
  }
  .separator {
    width: 1px;
    height: 10px;
    background: color-mix(in srgb, var(--primary-text) 20%, transparent);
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
