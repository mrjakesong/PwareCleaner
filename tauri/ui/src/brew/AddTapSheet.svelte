<!-- Add Tap (AddTapSheet of Views/Brew/TapManagementSection.swift): examples, the name, and the
     failure under the field. -->
<script lang="ts">
  import { onMount } from "svelte";
  import StandardSheet from "../lib/StandardSheet.svelte";
  import { api } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import { brewErrorText, loadTaps } from "./brewState.svelte";

  let { onclose }: { onclose: () => void } = $props();

  let name = $state("");
  let adding = $state(false);
  let error = $state("");
  let field: HTMLInputElement | undefined = $state();

  onMount(() => field?.focus());

  async function add() {
    if (name.trim() === "" || adding) return;
    error = "";
    adding = true;
    try {
      await api.brewAddTap(name);
      await loadTaps();
      onclose();
    } catch (failure) {
      error = t("Failed to add tap: %@", brewErrorText(failure));
    } finally {
      adding = false;
    }
  }

  function keydown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      event.preventDefault();
      onclose();
    } else if (event.key === "Enter") {
      event.preventDefault();
      void add();
    }
  }
</script>

<svelte:window onkeydown={keydown} />

<StandardSheet title={t("Add Tap")} width={450} height={400} {onclose}>
  {#snippet content()}
    <div class="help">
      <span class="subheadline">{t("Enter the tap name to add")}</span>
      <span class="caption strong">{t("Examples:")}</span>
      <span class="caption mono">• homebrew/cask-versions</span>
      <span class="caption mono">• user/tap</span>
      <span class="caption mono">• organization/repository</span>
    </div>
    <input
      bind:this={field}
      bind:value={name}
      class="field"
      placeholder={t("user/tap")}
      spellcheck="false"
      autocomplete="off"
      aria-label={t("user/tap")}
    />
    {#if error !== ""}
      <span class="caption error">{error}</span>
    {/if}
  {/snippet}
  {#snippet actionButtons()}
    <div class="actions">
      <button class="capsule control-capsule secondary" onclick={onclose}>{t("Cancel")}</button>
      <button class="capsule control-capsule accent" disabled={name.trim() === "" || adding} onclick={() => void add()}>
        {adding ? t("Adding...") : t("Add Tap")}
      </button>
    </div>
  {/snippet}
</StandardSheet>

<style>
  .help {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 16px;
    border-radius: 8px;
    background: var(--secondary-bg);
  }
  .subheadline {
    font-size: var(--font-subheadline);
    color: var(--secondary-text);
    margin-bottom: 4px;
  }
  .caption {
    font-size: var(--font-caption);
    color: var(--secondary-text);
  }
  .strong {
    font-weight: 600;
  }
  .mono {
    font-family: ui-monospace, monospace;
  }
  .field {
    padding: 8px 12px;
    border: none;
    outline: none;
    border-radius: 8px;
    background: var(--secondary-bg);
    -webkit-user-select: text;
    user-select: text;
  }
  .field::placeholder {
    color: var(--secondary-text);
  }
  .error {
    color: var(--red);
    -webkit-user-select: text;
    user-select: text;
  }
  .actions {
    display: flex;
    gap: 12px;
  }
  .capsule {
    padding: 4px 14px;
    font-size: var(--font-callout);
  }
  .capsule:disabled {
    opacity: 0.5;
  }
  .secondary {
    color: var(--secondary-text);
  }
  .accent {
    color: var(--accent);
  }
</style>
