<!-- ExpandableActionButton.swift: a capsule with the main action, and a chevron opening the
     other actions in a menu. -->
<script lang="ts" module>
  export interface Action {
    title: string;
    /** "white" on green, "red", "orange", "accent". */
    color: "white" | "red" | "orange" | "accent";
    disabled?: boolean;
    run: () => void;
  }
</script>

<script lang="ts">
  import Symbol from "../lib/Symbol.svelte";
  import { popupBelow } from "../lib/menu";

  let { primary, secondary = [], background = "secondary" }: { primary: Action; secondary?: Action[]; background?: "green" | "primary" | "secondary" } = $props();

  let chevron: HTMLButtonElement | undefined = $state();

  function showMore() {
    if (!chevron) return;
    void popupBelow(
      chevron,
      secondary.map((a) => ({ text: a.title, enabled: !a.disabled, action: a.run })),
    );
  }
</script>

<div class={[`capsule ${background}`, { disabled: primary.disabled }]}>
  <button class="primary {primary.color}" disabled={primary.disabled} onclick={primary.run}>{primary.title}</button>
  {#if secondary.length > 0}
    <span class="divider"></span>
    <button bind:this={chevron} class="chevron" aria-haspopup="menu" aria-label={primary.title} onclick={showMore}>
      <Symbol name="chevron.down" size={10} />
    </button>
  {/if}
</div>

<style>
  .capsule {
    display: inline-flex;
    align-items: center;
    border-radius: 20px;
    box-shadow:
      inset 0 1px 0 rgb(255 255 255 / 0.4),
      inset 0 -1px 0 rgb(0 0 0 / 0.3);
    white-space: nowrap;
  }
  .capsule.green {
    background: linear-gradient(var(--green), color-mix(in srgb, var(--green) 90%, black));
  }
  .capsule.primary {
    background: var(--primary-bg);
  }
  .capsule.secondary {
    background: var(--secondary-bg);
  }
  .capsule.disabled {
    opacity: 0.5;
  }
  .primary {
    padding: 4px 10px 4px 14px;
  }
  .white {
    color: white;
  }
  .red {
    color: var(--red);
  }
  .orange {
    color: var(--orange);
  }
  .accent {
    color: var(--accent);
  }
  .divider {
    width: 1px;
    height: 20px;
    background: color-mix(in srgb, var(--primary-text) 20%, transparent);
  }
  .chevron {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 24px;
    height: 24px;
    margin: 0 3px;
    color: var(--primary-text);
  }
</style>
