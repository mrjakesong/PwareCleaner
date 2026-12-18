<!-- The console at the bottom of the window (Views/Components/GlobalConsoleView.swift): the
     output in green on black, its line count, a handle to resize it, Copy and Clear. -->
<script lang="ts">
  import Symbol from "./Symbol.svelte";
  import { api } from "./api";
  import { consoleState, setConsoleHeight } from "./console.svelte";
  import { t } from "./i18n.svelte";
  import { popupAt } from "./menu";

  let scroller: HTMLDivElement | undefined = $state();
  let dragStart: { y: number; height: number } | undefined;

  const trimmed = $derived(consoleState.output.trim());
  const lineCount = $derived(trimmed === "" ? 0 : trimmed.split("\n").length);

  // Always at the bottom, as the Swift view scrolled to "consoleBottom".
  $effect(() => {
    void consoleState.output;
    void consoleState.height;
    if (scroller) scroller.scrollTop = scroller.scrollHeight;
  });

  function startResize(event: PointerEvent) {
    if (event.button !== 0) return;
    dragStart = { y: event.clientY, height: consoleState.height };
    (event.currentTarget as Element).setPointerCapture(event.pointerId);
  }
  function resize(event: PointerEvent) {
    if (!dragStart) return;
    consoleState.height = Math.min(Math.max(dragStart.height - (event.clientY - dragStart.y), 150), 400);
  }
  function endResize() {
    if (!dragStart) return;
    dragStart = undefined;
    setConsoleHeight(consoleState.height);
  }
  function resetMenu(event: MouseEvent) {
    popupAt(event, [{ text: t("Reset Size"), action: () => setConsoleHeight(200) }]);
  }
</script>

<div class="console" style:height="{consoleState.height}px">
  <div class="header">
    <div class="left">
      <span>{t("Console")}</span>
      {#if lineCount > 0 && trimmed !== "Ready.."}
        <span class="bar"></span>
        <span>{t("%lld lines", lineCount)}</span>
      {/if}
    </div>
    <div
      class="handle"
      role="separator"
      aria-orientation="horizontal"
      onpointerdown={startResize}
      onpointermove={resize}
      onpointerup={endResize}
      oncontextmenu={resetMenu}
    ></div>
    <div class="right">
      <button title={t("Copy console output to clipboard")} aria-label={t("Copy console output to clipboard")} onclick={() => void api.copyText(consoleState.output)}>
        <Symbol name="clipboard" size={13} />
      </button>
      <button title={t("Clear console output")} aria-label={t("Clear console output")} onclick={() => void api.consoleClear()}>
        <Symbol name="trash" size={13} />
      </button>
    </div>
  </div>
  <div class="divider"></div>
  <div class="output" bind:this={scroller}>
    <pre>{consoleState.output === "" ? t("Ready…") : consoleState.output}</pre>
  </div>
</div>

<style>
  .console {
    flex: none;
    margin: 8px;
    display: flex;
    flex-direction: column;
    border-radius: 20px;
    background: black;
    box-shadow: 0 0 10px black;
    overflow: hidden;
  }
  .header {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 8px 12px;
    font-family: ui-monospace, Menlo, monospace;
    font-size: var(--font-caption);
    color: var(--secondary-text);
  }
  .left,
  .right {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .right button {
    display: flex;
    color: var(--secondary-text);
  }
  .bar {
    width: 1px;
    height: 10px;
    background: var(--secondary-text);
  }
  .handle {
    position: absolute;
    left: 50%;
    top: 4px;
    width: 30px;
    height: 2px;
    margin-left: -15px;
    padding: 6px 0;
    background: var(--secondary-text);
    background-clip: content-box;
    cursor: ns-resize;
  }
  .divider {
    height: 1px;
    margin: 0 8px;
    background: color-mix(in srgb, var(--secondary-text) 40%, transparent);
  }
  .output {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 8px 12px;
  }
  pre {
    margin: 0;
    white-space: pre-wrap;
    word-break: break-word;
    font-family: ui-monospace, Menlo, monospace;
    font-size: var(--font-caption);
    line-height: 1.35;
    color: #30d158;
    -webkit-user-select: text;
    user-select: text;
  }
</style>
