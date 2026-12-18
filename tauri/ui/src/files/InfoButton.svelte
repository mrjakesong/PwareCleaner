<!-- InfoButton of AlinFoundation (Styles.swift): an "i" (or a warning triangle) that opens a
     popover 300 points wide with a text, and optional buttons under it. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import Symbol from "../lib/Symbol.svelte";

  let {
    text,
    label = "",
    warning = false,
    color = "",
    extra = undefined,
  }: { text: string; label?: string; warning?: boolean; color?: string; extra?: Snippet | undefined } = $props();

  let open = $state(false);
  let root: HTMLSpanElement | undefined = $state();

  $effect(() => {
    if (!open) return;
    const close = (event: MouseEvent) => {
      if (root && !root.contains(event.target as Node)) open = false;
    };
    document.addEventListener("mousedown", close);
    return () => document.removeEventListener("mousedown", close);
  });
</script>

<span class="info" bind:this={root}>
  <button
    class="trigger"
    class:warning
    style:color={color || null}
    onclick={(event) => {
      event.stopPropagation();
      open = !open;
    }}
    aria-expanded={open}
    aria-label={label || text}
  >
    <Symbol name={warning ? "exclamationmark.triangle.fill" : "info.circle.fill"} size={13} />
    {#if label}<span class="label">{label}</span>{/if}
  </button>
  {#if open}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="popover" onclick={(event) => event.stopPropagation()}>
      <p>{text}</p>
      {@render extra?.()}
    </div>
  {/if}
</span>

<style>
  .info {
    position: relative;
    display: inline-flex;
    padding: 0 5px;
  }
  .trigger {
    display: flex;
    align-items: center;
    gap: 5px;
    height: 16px;
    opacity: 0.7;
    cursor: pointer;
  }
  .trigger.warning {
    opacity: 1;
  }
  .label {
    font-size: var(--font-callout);
    opacity: 0.7;
  }
  .popover {
    position: absolute;
    top: calc(100% + 8px);
    left: 50%;
    transform: translateX(-50%);
    z-index: 100;
    width: 300px;
    padding: 16px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    border-radius: 10px;
    background: var(--secondary-bg);
    box-shadow:
      0 0 0 1px color-mix(in srgb, var(--primary-text) 12%, transparent),
      0 8px 24px rgb(0 0 0 / 0.25);
    font-size: var(--font-callout);
    color: var(--primary-text);
    white-space: normal;
    cursor: default;
  }
  p {
    margin: 0;
    text-align: center;
  }
</style>
