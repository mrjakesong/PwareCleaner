<!-- What `brew doctor` found (DoctorOutputSheet of Views/Brew/MaintenanceSection.swift). -->
<script lang="ts">
  import Symbol from "../lib/Symbol.svelte";
  import StandardSheet from "../lib/StandardSheet.svelte";
  import { t } from "../lib/i18n.svelte";

  let { output, onclose }: { output: string; onclose: () => void } = $props();

  const healthy = $derived(output.includes("Your system is ready to brew"));

  function keydown(event: KeyboardEvent) {
    if (event.key === "Escape" || event.key === "Enter") {
      event.preventDefault();
      onclose();
    }
  }
</script>

<svelte:window onkeydown={keydown} />

<StandardSheet title={t("Homebrew Doctor")} width={700} height={500} {onclose}>
  {#snippet content()}
    <div class="scroll">
      {#if healthy}
        <div class="healthy">
          <span class="green"><Symbol name="checkmark.circle.fill" size={48} /></span>
          <span class="headline">{t("Your Homebrew installation is healthy!")}</span>
          <span class="caption">{t("No issues detected")}</span>
        </div>
      {:else}
        <div class="issues">
          <span class="headline red">{t("Issues detected:")}</span>
          <pre>{output}</pre>
        </div>
      {/if}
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
  .healthy {
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
  }
  .issues {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 16px;
    border-radius: 8px;
    background: var(--secondary-bg);
  }
  pre {
    margin: 0;
    font-family: ui-monospace, monospace;
    font-size: var(--font-caption);
    white-space: pre-wrap;
    word-break: break-word;
    -webkit-user-select: text;
    user-select: text;
    cursor: text;
  }
  .headline {
    font-weight: 600;
  }
  .caption {
    font-size: var(--font-caption);
    color: var(--secondary-text);
  }
  .green {
    display: flex;
    color: var(--green);
  }
  .red {
    color: var(--red);
  }
  .capsule {
    padding: 4px 14px;
    font-size: var(--font-callout);
    color: var(--accent);
  }
</style>
