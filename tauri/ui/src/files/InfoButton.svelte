<!-- InfoButton of AlinFoundation (Styles.swift): an "i" (or a warning triangle) that opens a
     popover 300 points wide with a text, and optional buttons under it. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import Symbol from "../lib/Symbol.svelte";
  import { closesOnEscape } from "../lib/escape";

  let {
    text,
    label = "",
    warning = false,
    color = "",
    extra = undefined,
  }: { text: string; label?: string; warning?: boolean; color?: string; extra?: Snippet | undefined } = $props();

  let open = $state(false);
  let root: HTMLSpanElement | undefined = $state();
  let popover: HTMLDivElement | undefined = $state();
  /** The popover opens under the button, centred on it. Near an edge of the window it would be
   * cut ("View Error" sits at the bottom of the list): it then opens above, and moves sideways
   * by `shift` to stay in the window. */
  let above = $state(false);
  let shift = $state(0);
  const MARGIN = 8;

  $effect(() => {
    if (!open || !popover || !root) return;
    const button = root.getBoundingClientRect();
    // offsetWidth and offsetHeight: the size without the move applied below.
    const width = popover.offsetWidth;
    const height = popover.offsetHeight;
    const below = button.bottom + MARGIN + height <= window.innerHeight - MARGIN;
    above = !below && button.top - MARGIN - height >= MARGIN;
    const left = button.left + button.width / 2 - width / 2;
    shift = Math.max(MARGIN - left, Math.min(0, window.innerWidth - MARGIN - (left + width)));
  });

  $effect(() => {
    if (!open) return;
    const close = (event: MouseEvent) => {
      if (root && !root.contains(event.target as Node)) open = false;
    };
    document.addEventListener("mousedown", close);
    const forget = closesOnEscape(() => (open = false));
    return () => {
      document.removeEventListener("mousedown", close);
      forget();
    };
  });
</script>

<span class="info" bind:this={root}>
  <button
    class={["trigger", { warning }]}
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
    <div class={["popover", { above }]} bind:this={popover} style:--shift="{shift}px" onclick={(event) => event.stopPropagation()}>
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
    transform: translateX(calc(-50% + var(--shift, 0px)));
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
  .popover.above {
    top: auto;
    bottom: calc(100% + 8px);
  }
  p {
    margin: 0;
    text-align: center;
    /* A text in two paragraphs ("View Error") keeps its blank line. */
    white-space: pre-line;
  }
</style>
