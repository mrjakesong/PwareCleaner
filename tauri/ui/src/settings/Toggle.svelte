<!-- SettingsToggle of Style/Styles.swift: a capsule 40 × 24 with a knob 18 wide, in the accent
     colour when on. `mini`: the size of a `.controlSize(.mini)` switch. -->
<script lang="ts">
  import { t } from "../lib/i18n.svelte";

  let {
    checked,
    label,
    onchange,
    mini = false,
    title = undefined,
    disabled = false,
  }: {
    checked: boolean;
    label: string;
    onchange: (value: boolean) => void;
    mini?: boolean;
    title?: string | undefined;
    disabled?: boolean;
  } = $props();
</script>

<button
  class="toggle"
  class:on={checked}
  class:mini
  role="switch"
  aria-checked={checked}
  aria-label={label}
  {disabled}
  title={title ?? (checked ? t("Enabled") : t("Disabled"))}
  onclick={() => onchange(!checked)}
>
  <span class="knob"></span>
</button>

<style>
  .toggle {
    position: relative;
    flex: none;
    width: 40px;
    height: 24px;
    border-radius: 12px;
    background: color-mix(in srgb, var(--primary-text) 12%, transparent);
  }
  .knob {
    position: absolute;
    top: 3px;
    left: 3px;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: var(--secondary-text);
    transform: translateX(0);
    transition: transform 0.2s var(--ease);
  }
  .on .knob {
    background: var(--accent);
    transform: translateX(16px);
  }
  .mini {
    width: 26px;
    height: 15px;
    border-radius: 7.5px;
  }
  .mini .knob {
    top: 2px;
    left: 2px;
    width: 11px;
    height: 11px;
  }
  .mini.on .knob {
    transform: translateX(11px);
  }
</style>
