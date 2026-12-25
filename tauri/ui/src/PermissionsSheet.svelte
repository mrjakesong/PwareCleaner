<!-- The permissions of the app (port of PermissionsSheetView in
     Views/Components/PermissionsSheetView.swift): Full Disk Access, its state, a button to
     its page in System Settings, Retry and Close. -->
<script lang="ts">
  import Symbol from "./lib/Symbol.svelte";
  import { closesOnEscape } from "./lib/escape";
  import { api } from "./lib/api";
  import { t } from "./lib/i18n.svelte";
  import { appState, checkPermissions } from "./state.svelte";

  let { onclose }: { onclose: () => void } = $props();

  $effect(() => closesOnEscape(() => onclose()));
</script>

<div class="backdrop">
  <div class="sheet" role="dialog" aria-modal="true" aria-labelledby="permissions-title">
    <h2 id="permissions-title">{t("Permission Status")}</h2>
    <div class="divider"></div>
    <div class="row">
      <span class={["state", { granted: appState.fullDiskAccess }]}>
        <Symbol name={appState.fullDiskAccess ? "checkmark.circle.fill" : "xmark.circle.fill"} size={13} />
      </span>
      <span class="name">{t("Full Disk Access")}</span>
      <button class="view" onclick={() => void api.openFullDiskAccessSettings()}>{t("View")}</button>
    </div>
    <div class="divider"></div>
    <div class="buttons">
      <button onclick={() => void checkPermissions()}>{t("Retry")}</button>
      <button onclick={onclose}>{t("Close")}</button>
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
    width: 300px;
    margin-top: var(--titlebar-height);
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    border-radius: 12px;
    background: var(--primary-bg);
    box-shadow: 0 12px 40px rgb(0 0 0 / 0.35);
  }
  h2 {
    margin: 0;
    text-align: center;
    font-size: var(--font-title2);
    font-weight: 400;
  }
  .divider {
    height: 1px;
    background: color-mix(in srgb, var(--primary-text) 10%, transparent);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 5px;
  }
  .state {
    display: flex;
    color: var(--red);
  }
  .state.granted {
    color: var(--green);
  }
  .name {
    flex: 1;
  }
  .view {
    color: var(--accent);
  }
  .buttons {
    display: flex;
    justify-content: center;
    gap: 8px;
  }
  .buttons button {
    padding: 3px 12px;
    border-radius: 6px;
    background: color-mix(in srgb, var(--primary-text) 10%, transparent);
  }
</style>
