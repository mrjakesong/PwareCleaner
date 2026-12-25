<!-- CircleCheckboxButtonStyle: an empty circle, or a filled tick in the accent colour. -->
<script lang="ts">
  import Symbol from "./Symbol.svelte";

  let {
    checked,
    label,
    ontoggle,
    disabled = false,
  }: { checked: boolean; label: string; ontoggle: () => void; disabled?: boolean } = $props();
</script>

<button class={["checkbox", { checked }]} role="checkbox" aria-checked={checked} aria-label={label} {disabled} onclick={ontoggle}>
  <Symbol name={checked ? "checkmark.circle.fill" : "circle"} size={15} />
</button>

<style>
  .checkbox {
    display: flex;
    align-items: center;
    color: var(--secondary-text);
  }
  .checkbox.checked {
    color: var(--accent);
  }
  .checkbox:active {
    opacity: 0.7;
  }
</style>
