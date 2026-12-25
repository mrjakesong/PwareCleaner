<!-- The Auto Update section (Views/Brew/AutoUpdateSection.swift): the status with the main
     switch, the actions applied to every schedule, and the schedules with View Log and Add
     Schedule. The agent itself is written by app/src/ui_brew_autoupdate.rs.

     The rows are kept here with their saved versions: a save, a deletion, a schedule's switch or
     an action writes the saved schedules only (the Swift app also wrote the changes not yet
     saved of the other rows). Every failure is shown, as in Swift. -->
<script lang="ts">
  import { onMount, untrack } from "svelte";
  import Symbol from "../lib/Symbol.svelte";
  import { api, type BrewAutoUpdateActions, type BrewAutoUpdateError, type BrewAutoUpdateState, type BrewSchedule } from "../lib/api";
  import CircleCheckbox from "../lib/CircleCheckbox.svelte";
  import { language, t } from "../lib/i18n.svelte";
  import { pref } from "../lib/prefs.svelte";
  import Toggle from "../settings/Toggle.svelte";
  import { brew } from "./brewState.svelte";
  import LogSheet from "./LogSheet.svelte";
  import ScheduleRow from "./ScheduleRow.svelte";
  import { clockSymbols, isEditing, newSchedule, savedList, type ClockSymbols } from "./schedules";

  const scrollIndicators = pref("settings.interface.scrollIndicators");

  let loaded = $state(false);
  let enabled = $state(false);
  let agentLoaded = $state(false);
  let logExists = $state(false);
  let actions = $state<BrewAutoUpdateActions>({ update: true, upgrade: true, cleanup: false });
  /** The rows as shown. */
  let rows = $state<BrewSchedule[]>([]);
  /** Their saved versions (`originalSchedules`). */
  let saved = $state<BrewSchedule[]>([]);
  let logText = $state<string | null>(null);
  let twelveHour = $state(false);
  const clock: ClockSymbols = $derived(clockSymbols(language(), twelveHour));

  const enabledCount = $derived(savedList(rows, saved).filter((s) => s.isEnabled).length);
  /** `AutoUpdateStatus`. */
  const status = $derived(!enabled ? "disabled" : enabledCount > 0 && agentLoaded ? "active" : "pending");

  function errorText(error: unknown): string {
    const e = error as BrewAutoUpdateError | undefined;
    switch (e?.kind) {
      case "invalidFormat":
        return t("Invalid plist format: %@", e.detail);
      case "fileWriteFailed":
        return e.detail ? `${t("Failed to write plist file to LaunchAgents directory")}\n\n${e.detail}` : t("Failed to write plist file to LaunchAgents directory");
      case "registrationFailed":
        return t("Failed to register LaunchAgent: %@", e.detail);
      case "logUnreadable":
        return t("Could not read log file");
      default:
        return typeof error === "string" && error ? error : t("Unknown error");
    }
  }

  async function failed(error: unknown) {
    console.error(error);
    await api.showAlert("warning", t("Error"), errorText(error), [t("Okay")]);
  }

  /** The whole state, rows included (`loadSchedule`, `refreshState`). */
  function show(state: BrewAutoUpdateState) {
    enabled = state.enabled;
    agentLoaded = state.agentLoaded;
    logExists = state.logExists;
    actions = { ...state.actions };
    rows = state.schedules.map((s) => ({ ...s }));
    saved = state.schedules.map((s) => ({ ...s }));
  }

  /** The agent's state after a change; the rows stay as they are. */
  function showAgent(state: BrewAutoUpdateState) {
    agentLoaded = state.agentLoaded;
    logExists = state.logExists;
  }

  async function load() {
    try {
      show(await api.brewAutoUpdateState());
    } catch (error) {
      await failed(error);
    } finally {
      loaded = true;
    }
  }

  onMount(() => {
    api
      .usesTwelveHourClock()
      .then((value) => (twelveHour = value))
      .catch(console.error);
    void load();
  });
  const refreshAtMount = untrack(() => brew.autoUpdateRefresh);
  $effect(() => {
    if (brew.autoUpdateRefresh !== refreshAtMount) untrack(() => void load());
  });

  /** `applySchedule` with the saved schedules. */
  async function apply() {
    try {
      showAgent(await api.brewAutoUpdateApply(savedList(rows, saved), { ...actions }));
    } catch (error) {
      await failed(error);
      // What launchd has now.
      try {
        showAgent(await api.brewAutoUpdateState());
      } catch {
        // Already said.
      }
    }
  }

  /** The main switch (`toggleEnabled`). */
  async function setEnabled(value: boolean) {
    enabled = value;
    try {
      show(await api.brewAutoUpdateSetEnabled(value, savedList(rows, saved), { ...actions }));
    } catch (error) {
      await failed(error);
      await load();
    }
  }

  function toggleAction(key: keyof BrewAutoUpdateActions) {
    actions[key] = !actions[key];
    void apply();
  }

  function change(index: number, changed: BrewSchedule) {
    rows[index] = changed;
  }

  /** A schedule's switch: saved at once, without saving the row's other changes. */
  function toggleRow(index: number, value: boolean) {
    const row = rows[index];
    if (!row) return;
    row.isEnabled = value;
    const original = saved.find((s) => s.id === row.id);
    if (original) original.isEnabled = value;
    void apply();
  }

  function save(index: number) {
    const row = rows[index];
    if (!row) return;
    const at = saved.findIndex((s) => s.id === row.id);
    if (at >= 0) saved[at] = { ...row };
    else saved.push({ ...row });
    void apply();
  }

  function revert(index: number) {
    const row = rows[index];
    const original = row && saved.find((s) => s.id === row.id);
    if (row && original) rows[index] = { ...original, isEnabled: row.isEnabled };
  }

  function remove(index: number) {
    const row = rows[index];
    if (!row) return;
    rows.splice(index, 1);
    saved = saved.filter((s) => s.id !== row.id);
    void apply();
  }

  async function viewLog() {
    try {
      logText = await api.brewAutoUpdateLog();
    } catch (error) {
      await failed(error);
    }
  }
</script>

<div class={["scroll", { "no-indicators": !scrollIndicators.value }]}>
  {#if loaded}
    <section>
      <div class="line">
        <div class="titles">
          <div class="title-line">
            <span class="headline">{t("Status")}</span>
            {#if status === "disabled"}
              <span class="red" title={t("Automatic updates are disabled")}><Symbol name="xmark.circle.fill" size={12} /></span>
            {:else if status === "pending"}
              <span class="orange" title={t("Waiting for schedules to be configured")}><Symbol name="clock.fill" size={12} /></span>
            {:else}
              <span class="green" title={t("LaunchAgent is active")}><Symbol name="checkmark.circle.fill" size={12} /></span>
            {/if}
          </div>
          <span class="callout secondary">
            {#if status === "disabled"}
              {t("Disabled")}
            {:else if status === "pending"}
              {t("Pending schedules")}
            {:else}
              {t("%lld active schedules", enabledCount)}
            {/if}
          </span>
        </div>
        <span class="spacer"></span>
        <Toggle
          checked={enabled}
          label={enabled ? t("Disable automatic updates (preserves schedule)") : t("Enable automatic updates")}
          title={enabled ? t("Disable automatic updates (preserves schedule)") : t("Enable automatic updates")}
          onchange={(value) => void setEnabled(value)}
        />
      </div>

      <div class="separator"></div>

      <div class="actions">
        <span class="subheadline secondary">{t("Actions (applied to all schedules)")}</span>
        <div class={["checks", { dimmed: !enabled }]}>
          {#each [{ key: "update", title: "Update Homebrew", help: "Update Homebrew itself" }, { key: "upgrade", title: "Upgrade Packages", help: "Upgrade currently installed packages" }, { key: "cleanup", title: "Cleanup", help: "Remove orphaned dependencies, old package versions and scrub download cache" }] as const as item (item.key)}
            <label class="check" title={t(item.help)}>
              <CircleCheckbox checked={actions[item.key]} label={t(item.title)} disabled={!enabled} ontoggle={() => toggleAction(item.key)} />
              <span>{t(item.title)}</span>
            </label>
          {/each}
        </div>
      </div>
    </section>

    <section>
      <div class="line">
        <span class="headline">{t("Schedule")}</span>
        <span class="spacer"></span>
        <div class="buttons">
          {#if logExists}
            <button class="capsule control-capsule" title={t("View homebrew-autoupdate.log")} onclick={() => void viewLog()}>
              <Symbol name="doc.text" size={11} />{t("View Log")}
            </button>
          {/if}
          <button class="add" disabled={!enabled} title={t("Add a new schedule occurrence")} onclick={() => rows.push(newSchedule())}>
            <Symbol name="plus" size={11} />{t("Add Schedule")}
          </button>
        </div>
      </div>

      {#if rows.length === 0}
        <div class="empty">
          <span class="callout secondary">{t("No schedules configured")}</span>
          {#if enabled}
            <span class="caption secondary">{t("Add a schedule to activate automatic updates")}</span>
          {/if}
        </div>
      {:else}
        <div class="separator"></div>
        <div class="rows">
          {#each rows as row, index (row.id)}
            {const original = $derived(saved.find((s) => s.id === row.id))}
            <ScheduleRow
              schedule={row}
              disabled={!enabled}
              editing={isEditing(row, original)}
              isNew={!original}
              {clock}
              onchange={(changed) => change(index, changed)}
              ontoggle={(value) => toggleRow(index, value)}
              onsave={() => save(index)}
              onrevert={() => revert(index)}
              ondelete={() => remove(index)}
            />
          {/each}
        </div>
      {/if}
    </section>
  {:else}
    <div class="loading"><span class="spinner" role="progressbar"></span></div>
  {/if}
</div>

{#if logText !== null}
  <LogSheet text={logText} onclose={() => (logText = null)} />
{/if}

<style>
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 20px;
    padding: 20px 20px 40px;
  }
  .scroll.no-indicators {
    scrollbar-width: none;
  }
  .scroll.no-indicators::-webkit-scrollbar {
    display: none;
  }
  section {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 16px;
  }
  .line {
    display: flex;
    align-items: center;
  }
  .titles {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .title-line {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .headline {
    font-weight: 600;
  }
  .subheadline {
    font-size: var(--font-subheadline, var(--font-callout));
  }
  .callout {
    font-size: var(--font-callout);
  }
  .caption {
    font-size: var(--font-caption);
  }
  .secondary {
    color: var(--secondary-text);
  }
  .spacer {
    flex: 1;
  }
  .separator {
    height: 1px;
    background: color-mix(in srgb, var(--primary-text) 12%, transparent);
  }
  .actions {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .checks {
    display: flex;
    gap: 20px;
  }
  .checks.dimmed {
    opacity: 0.5;
  }
  .check {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .buttons {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .capsule {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 12px;
    font-size: var(--font-callout);
  }
  .add {
    display: flex;
    align-items: center;
    gap: 5px;
    font-size: var(--font-callout);
    color: var(--accent);
  }
  .add:disabled {
    opacity: 0.4;
  }
  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    padding: 20px 0;
  }
  .rows {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .loading {
    display: flex;
    justify-content: center;
    padding: 40px;
  }
  .green,
  .red,
  .orange {
    display: flex;
  }
  .green {
    color: var(--green);
  }
  .red {
    color: var(--red);
  }
  .orange {
    color: var(--orange);
  }
</style>
