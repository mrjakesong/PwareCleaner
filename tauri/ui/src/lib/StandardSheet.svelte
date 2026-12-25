<!-- StandardSheetView of Views/Components/StandardSheetView.swift: a sheet with its title and
     close button, its content, and a bottom bar (selection controls on the left and actions on
     the right, or the actions in the middle). Escape closes it, as its close button does. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import Symbol from "./Symbol.svelte";
  import { closesOnEscape } from "./escape";
  import { t } from "./i18n.svelte";

  let {
    title,
    width = 600,
    height = 500,
    onclose,
    closable = true,
    content,
    selectionControls = undefined,
    actionButtons,
  }: {
    title: string;
    width?: number;
    height?: number;
    onclose: () => void;
    /** False while the sheet is at work and its Cancel button is off. */
    closable?: boolean;
    content: Snippet;
    selectionControls?: Snippet | undefined;
    actionButtons: Snippet;
  } = $props();

  $effect(() => closesOnEscape(() => closable && onclose()));
</script>

<div class="backdrop">
  <div class="sheet" role="dialog" aria-modal="true" aria-label={title} style:width="{width}px" style:height="{height}px">
    <div class="header">
      <h2>{title}</h2>
      <button class="close" onclick={onclose} disabled={!closable} aria-label={t("Close")} title={t("Close")}>
        <Symbol name="xmark.circle.fill" size={15} />
      </button>
    </div>
    <div class="divider"></div>
    <div class="content">{@render content()}</div>
    <div class="divider"></div>
    <div class={["bottom", { centered: !selectionControls }]}>
      {#if selectionControls}
        {@render selectionControls()}
        <span class="spacer"></span>
      {/if}
      {@render actionButtons()}
    </div>
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 200;
    display: flex;
    justify-content: center;
    align-items: flex-start;
    background: rgb(0 0 0 / 0.15);
  }
  .sheet {
    max-width: calc(100% - 40px);
    max-height: calc(100% - 64px);
    margin-top: var(--titlebar-height);
    display: flex;
    flex-direction: column;
    border-radius: 12px;
    background: var(--primary-bg);
    box-shadow: 0 12px 40px rgb(0 0 0 / 0.35);
    overflow: hidden;
  }
  .header {
    display: flex;
    align-items: center;
    padding: 20px;
  }
  h2 {
    flex: 1;
    margin: 0;
    font-size: var(--font-title2);
    font-weight: 700;
  }
  .close {
    display: flex;
    color: var(--secondary-text);
  }
  .close:disabled {
    opacity: 0.5;
  }
  .divider {
    height: 1px;
    flex: none;
    background: color-mix(in srgb, var(--primary-text) 10%, transparent);
  }
  .content {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 20px;
    padding: 20px 20px 0;
  }
  .bottom {
    display: flex;
    align-items: center;
    padding: 20px;
  }
  .bottom.centered {
    justify-content: center;
  }
  .spacer {
    flex: 1;
  }
</style>
