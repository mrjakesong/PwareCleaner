<!-- A Picker with the menu style: the value chosen with up and down chevrons; a click opens the
     choices in a native menu, the one chosen ticked. `plain`: without its background, as
     `.minimalistPicker()` (`buttonStyle(.plain)`). -->
<script lang="ts" generics="T">
  import Symbol from "../lib/Symbol.svelte";
  import { popupBelow } from "../lib/menu";

  let {
    value,
    options,
    label,
    onchange,
    plain = false,
    disabled = false,
  }: {
    value: T;
    options: { value: T; text: string }[];
    label: string;
    onchange: (value: T) => void;
    plain?: boolean;
    disabled?: boolean;
  } = $props();

  let button: HTMLButtonElement | undefined = $state();
  const current = $derived(options.find((o) => o.value === value)?.text ?? "");

  function open() {
    if (!button) return;
    void popupBelow(
      button,
      options.map((o) => ({ text: o.text, checked: o.value === value, action: () => onchange(o.value) })),
    );
  }
</script>

<button bind:this={button} class={["popup", { plain }]} {disabled} onclick={open} aria-label={label} aria-haspopup="menu">
  <span>{current}</span>
  <Symbol name="chevron.up.chevron.down" size={9} />
</button>

<style>
  .popup {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 3px 6px 3px 9px;
    border-radius: 6px;
    font-size: var(--font-body);
    background: color-mix(in srgb, var(--primary-text) 8%, transparent);
    box-shadow: 0 0.5px 1px rgb(0 0 0 / 0.2);
  }
  .popup.plain {
    gap: 4px;
    padding: 2px 2px;
    background: none;
    box-shadow: none;
    font-variant-numeric: tabular-nums;
  }
</style>
