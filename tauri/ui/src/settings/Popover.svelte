<!-- A SwiftUI popover: its content in a rounded panel next to the button that opened it,
     closed by a click elsewhere or Escape. `edge` is where the panel sits: below the button, or
     on its left (arrowEdge .trailing). -->
<script lang="ts">
  import type { Snippet } from "svelte";

  let {
    open = $bindable(false),
    edge = "below",
    align = "center",
    background = "",
    anchor,
    children,
    onclose = undefined,
  }: {
    open?: boolean;
    edge?: "below" | "above" | "left";
    /** Below or above: centred on the button, or lined up with its start or its end so that
     * the panel stays in the window. */
    align?: "start" | "center" | "end";
    background?: string;
    anchor: Snippet;
    children: Snippet;
    onclose?: (() => void) | undefined;
  } = $props();

  function close() {
    open = false;
    onclose?.();
  }

  let root: HTMLSpanElement | undefined = $state();

  $effect(() => {
    if (!open) return;
    const outside = (event: MouseEvent) => {
      if (root && !root.contains(event.target as Node)) close();
    };
    const escape = (event: KeyboardEvent) => {
      if (event.key === "Escape") close();
    };
    document.addEventListener("mousedown", outside);
    document.addEventListener("keydown", escape);
    return () => {
      document.removeEventListener("mousedown", outside);
      document.removeEventListener("keydown", escape);
    };
  });
</script>

<span class="anchor" bind:this={root}>
  {@render anchor()}
  {#if open}
    <div class="popover {edge} align-{align}" role="dialog" style:background={background || null}>
      {@render children()}
    </div>
  {/if}
</span>

<style>
  .anchor {
    position: relative;
    display: inline-flex;
  }
  .popover {
    position: absolute;
    z-index: 100;
    border-radius: 10px;
    background: var(--secondary-bg);
    box-shadow:
      0 0 0 1px color-mix(in srgb, var(--primary-text) 12%, transparent),
      0 8px 24px rgb(0 0 0 / 0.25);
  }
  .below {
    top: calc(100% + 8px);
  }
  .above {
    bottom: calc(100% + 8px);
  }
  .below.align-center,
  .above.align-center {
    left: 50%;
    transform: translateX(-50%);
  }
  .below.align-start,
  .above.align-start {
    left: 0;
  }
  .below.align-end,
  .above.align-end {
    right: 0;
  }
  .left {
    right: calc(100% + 8px);
    top: 50%;
    transform: translateY(-50%);
  }
</style>
