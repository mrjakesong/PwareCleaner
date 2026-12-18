<!-- LogViewerSheet of Views/Brew/LogViewerSheet.swift: the log of the last scheduled Homebrew
     update, in a monospaced font, selectable. -->
<script lang="ts">
  import StandardSheet from "../lib/StandardSheet.svelte";
  import { t } from "../lib/i18n.svelte";

  let { text, onclose }: { text: string; onclose: () => void } = $props();

  function keydown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      event.preventDefault();
      onclose();
    }
  }
</script>

<svelte:window onkeydown={keydown} />

<StandardSheet title={t("Homebrew Auto-Update Log")} width={700} height={500} {onclose}>
  {#snippet content()}
    <div class="scroll">
      <pre>{text}</pre>
    </div>
  {/snippet}
  {#snippet actionButtons()}
    <button class="capsule control-capsule" onclick={onclose}>{t("Close")}</button>
  {/snippet}
</StandardSheet>

<style>
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }
  pre {
    margin: 0;
    font-family: ui-monospace, monospace;
    font-size: var(--font-body);
    color: var(--primary-text);
    white-space: pre-wrap;
    word-break: break-word;
    -webkit-user-select: text;
    user-select: text;
    cursor: text;
  }
  .capsule {
    padding: 4px 14px;
    font-size: var(--font-callout);
    color: var(--accent);
  }
</style>
