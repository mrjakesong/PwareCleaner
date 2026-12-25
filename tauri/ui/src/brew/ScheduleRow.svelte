<!-- ScheduleRow of Views/Brew/AutoUpdateSection.swift: the schedule's switch (saved at once),
     then its frequency, weekday or day of the month, hour and minute (AM/PM on a 12-hour
     clock), and Save and Revert while it is changed, Delete always. A changed or new schedule
     has a dashed border. -->
<script lang="ts">
  import Symbol from "../lib/Symbol.svelte";
  import type { BrewSchedule } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import PopUpButton from "../settings/PopUpButton.svelte";
  import Toggle from "../settings/Toggle.svelte";
  import { hourChoices, shownHour, storedHour, type ClockSymbols } from "./schedules";

  let {
    schedule,
    disabled,
    editing,
    isNew,
    clock,
    onchange,
    ontoggle,
    onsave,
    onrevert,
    ondelete,
  }: {
    schedule: BrewSchedule;
    disabled: boolean;
    editing: boolean;
    isNew: boolean;
    clock: ClockSymbols;
    onchange: (changed: BrewSchedule) => void;
    ontoggle: (enabled: boolean) => void;
    onsave: () => void;
    onrevert: () => void;
    ondelete: () => void;
  } = $props();

  const two = (n: number) => String(n).padStart(2, "0");
  const isPM = $derived(schedule.hour >= 12);

  const frequencies = $derived([
    { value: "Daily" as const, text: t("Daily") },
    { value: "Weekly" as const, text: t("Weekly") },
    { value: "Monthly" as const, text: t("Monthly") },
  ]);
  const weekdays = $derived(clock.weekdays.map((text, value) => ({ value, text })));
  const days = Array.from({ length: 28 }, (_, i) => ({ value: i + 1, text: String(i + 1) }));
  const hours = $derived(hourChoices(clock.twelveHour).map((value) => ({ value, text: two(value) })));
  const minutes = Array.from({ length: 60 }, (_, value) => ({ value, text: two(value) }));
  const periods = $derived([
    { value: false, text: clock.am },
    { value: true, text: clock.pm },
  ]);

  function change(fields: Partial<BrewSchedule>) {
    onchange({ ...schedule, ...fields });
  }

  /** As the Swift row: the frequency alone changes; the weekday or day shows its default
   * (Sunday, the 1st) until chosen, and is written so in the agent. */
  function setFrequency(frequency: BrewSchedule["frequency"]) {
    change({ frequency });
  }
</script>

<div class={["row", { disabled }]}>
  <Toggle
    mini
    checked={schedule.isEnabled}
    label={schedule.isEnabled ? t("Schedule is enabled") : t("Schedule is disabled")}
    title={schedule.isEnabled ? t("Schedule is enabled") : t("Schedule is disabled")}
    {disabled}
    onchange={ontoggle}
  />
  <div class={["frame", { editing }]}>
    <div class="box">
      <PopUpButton plain {disabled} value={schedule.frequency} options={frequencies} label={t("Schedule")} onchange={setFrequency} />
      <span class="divider"></span>

      {#if schedule.frequency === "Weekly"}
        <PopUpButton plain {disabled} value={schedule.weekday ?? 0} options={weekdays} label={t("Weekly")} onchange={(weekday) => change({ weekday })} />
        <span class="divider"></span>
      {/if}

      {#if schedule.frequency === "Monthly"}
        <PopUpButton
          plain
          {disabled}
          value={schedule.dayOfMonth ?? 1}
          options={days}
          label={t("Monthly")}
          onchange={(dayOfMonth) => change({ dayOfMonth })}
        />
        <span class="divider"></span>
      {/if}

      <div class="time">
        <PopUpButton
          plain
          {disabled}
          value={shownHour(schedule.hour, clock.twelveHour)}
          options={hours}
          label={t("Schedule")}
          onchange={(shown) => change({ hour: storedHour(shown, isPM, clock.twelveHour) })}
        />
        <span class="colon">:</span>
        <PopUpButton plain {disabled} value={schedule.minute} options={minutes} label={t("Schedule")} onchange={(minute) => change({ minute })} />
      </div>

      {#if clock.twelveHour}
        <PopUpButton
          plain
          {disabled}
          value={isPM}
          options={periods}
          label={t("Schedule")}
          onchange={(pm) => change({ hour: storedHour(shownHour(schedule.hour, true), pm, true) })}
        />
      {/if}

      <span class="spacer"></span>

      {#if editing}
        <button class="round green" {disabled} title={t("Save this schedule")} aria-label={t("Save this schedule")} onclick={onsave}>
          <Symbol name="checkmark.circle" size={16} weight="light" />
        </button>
      {/if}
      {#if editing && !isNew}
        <button class="round blue" {disabled} title={t("Revert to original schedule")} aria-label={t("Revert to original schedule")} onclick={onrevert}>
          <Symbol name="arrow.counterclockwise.circle" size={16} weight="light" />
        </button>
      {/if}
      <button class="round red" {disabled} title={t("Delete this schedule")} aria-label={t("Delete this schedule")} onclick={ondelete}>
        <Symbol name="xmark.circle" size={16} weight="light" />
      </button>
    </div>
  </div>
</div>

<style>
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .row.disabled {
    opacity: 0.4;
  }
  .frame {
    flex: 1;
    min-width: 0;
    padding: 6px;
    border-radius: 8px;
    border: 1px dashed transparent;
  }
  .frame.editing {
    border-color: var(--accent);
  }
  .box {
    display: flex;
    align-items: center;
    gap: 5px;
    padding: 8px 13px;
    border-radius: 8px;
    background: var(--primary-bg);
  }
  .divider {
    align-self: stretch;
    width: 1px;
    margin-right: 12px;
    background: color-mix(in srgb, var(--primary-text) 15%, transparent);
  }
  .time {
    display: flex;
    align-items: center;
    gap: 2px;
  }
  .colon {
    font-size: var(--font-title3);
    color: var(--secondary-text);
  }
  .spacer {
    flex: 1;
  }
  .round {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 16px;
    height: 16px;
    border-radius: 50%;
  }
  .round:active {
    opacity: 0.7;
  }
  .green {
    color: var(--green);
    background: color-mix(in srgb, var(--green) 30%, transparent);
  }
  .blue {
    color: var(--blue);
    background: color-mix(in srgb, var(--blue) 30%, transparent);
  }
  .red {
    color: var(--red);
    background: color-mix(in srgb, var(--red) 30%, transparent);
  }
</style>
