<!-- Help › Debug Console (port of AlinFoundation's ConsoleView): the last 50 lines of the
     app's log, newest first; a click copies a line, the buttons copy or clear them all. -->
<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import Symbol from "../lib/Symbol.svelte";
  import { api } from "../lib/api";
  import { language, t } from "../lib/i18n.svelte";
  import { getPref } from "../lib/prefs.svelte";
  import { applyTheme, isDark } from "../lib/theme.svelte";

  let logs = $state<{ time: number; text: string }[]>([]);
  let showCopy = $state(false);
  let twelveHours = $state(false);
  let timer: ReturnType<typeof setInterval> | undefined;
  let copyTimer: ReturnType<typeof setTimeout> | undefined;

  $effect(() => {
    isDark();
    getPref("settings.interface.customDarkColors");
    getPref("settings.interface.customLightColors");
    applyTheme();
  });

  /** "[Dec 18, 08:05:09]": the template "MMMdjmmss" of the Swift app, with the Mac's clock. */
  const stamp = $derived.by(() => {
    const formatter = new Intl.DateTimeFormat(language(), {
      month: "short",
      day: "numeric",
      hour: "numeric",
      minute: "2-digit",
      second: "2-digit",
      hour12: twelveHours,
    });
    return (seconds: number) => `[${formatter.format(new Date(seconds * 1000))}]`;
  });
  const lines = $derived(logs.map((l) => `${stamp(l.time)} ${l.text}`));

  async function load() {
    logs = await api.debugLogs();
  }

  onMount(() => {
    void api.usesTwelveHourClock().then((v) => (twelveHours = v)).catch(() => {});
    void load().catch(() => {});
    // The Swift view followed LogStorage as it changed: read again every second.
    timer = setInterval(() => void load().catch(() => {}), 1000);
  });
  onDestroy(() => {
    clearInterval(timer);
    clearTimeout(copyTimer);
  });

  function copied(text: string) {
    void api.copyText(text);
    showCopy = true;
    clearTimeout(copyTimer);
    copyTimer = setTimeout(() => (showCopy = false), 2000);
  }

  async function clear() {
    await api.clearDebugLogs();
    logs = [];
  }
</script>

<div class="window">
  <div class="header" data-tauri-drag-region>
    <span class="title" data-tauri-drag-region>{t("Console Logs")}</span>
    <div class="toolbar-group control-capsule">
      <button class="tool blue" title={t("Copy all logs")} disabled={lines.length === 0} onclick={() => copied(lines.join("\n"))}>
        <Symbol name="doc.on.doc" size={14} />
      </button>
      <button class="tool red" title={t("Clear all logs")} disabled={lines.length === 0} onclick={() => void clear()}>
        <Symbol name="trash" size={14} />
      </button>
    </div>
  </div>

  {#if lines.length === 0}
    <div class="empty">{t("No logs available to view")}</div>
  {:else}
    <ul class="list">
      {#each [...lines].reverse() as line, index (index)}
        <li><button class="line" onclick={() => copied(line)}>{line}</button></li>
      {/each}
    </ul>
    <p class="hint">{t("Click a log line to individually copy")}</p>
  {/if}

  {#if showCopy}
    <div class="copied"><Symbol name="checkmark" size={30} /></div>
  {/if}
</div>

<style>
  .window {
    position: relative;
    height: 100vh;
    display: flex;
    flex-direction: column;
    background: var(--primary-bg);
    color: var(--primary-text);
  }
  /* The top bar, as in the other windows (--titlebar-… in lib/base.css). */
  .header {
    position: relative;
    display: flex;
    flex: none;
    align-items: center;
    justify-content: center;
    height: var(--titlebar-height);
    padding: 0 16px 0 var(--titlebar-start);
  }
  .title {
    font-weight: 600;
    font-size: var(--font-body);
  }
  .tool {
    display: flex;
    align-items: center;
    justify-content: center;
    min-width: 30px;
    height: 28px;
    border: none;
    border-radius: 14px;
    background: none;
  }
  .tool:hover:not(:disabled) {
    background: color-mix(in srgb, var(--primary-text) 10%, transparent);
  }
  .tool.blue {
    color: var(--blue);
  }
  .tool.red {
    color: var(--red);
  }
  .tool:disabled {
    opacity: 0.4;
  }
  .empty {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 14px;
    font-weight: 500;
    color: var(--secondary-text, gray);
  }
  .list {
    flex: 1;
    overflow-y: auto;
    list-style: none;
    margin: 0 16px 16px;
    padding: 4px 0;
    border-radius: 8px;
    background: var(--secondary-bg);
  }
  .line {
    display: block;
    width: 100%;
    padding: 5px 10px;
    border: none;
    background: none;
    color: inherit;
    text-align: left;
    font: 12px ui-monospace, Menlo, monospace;
    white-space: pre-wrap;
    word-break: break-word;
    cursor: default;
  }
  .line:hover {
    background: color-mix(in srgb, var(--primary-text) 6%, transparent);
  }
  .hint {
    margin: 0 0 16px;
    text-align: center;
    font-size: var(--font-callout);
    color: color-mix(in srgb, var(--primary-text) 25%, transparent);
  }
  .copied {
    position: absolute;
    top: 50%;
    left: 50%;
    transform: translate(-50%, -50%);
    padding: 16px;
    border-radius: 8px;
    background: color-mix(in srgb, var(--primary-text) 10%, transparent);
    color: var(--green);
  }
</style>
