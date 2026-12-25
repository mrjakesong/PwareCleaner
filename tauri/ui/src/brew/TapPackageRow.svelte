<!-- A package of a tap (TapPackageRowView of Views/Brew/TapManagementSection.swift): Install
     ("tap/name"), or Installed with an uninstall button; asks first when confirmation alerts are
     on. The Swift row only printed its failures to the console: they are shown. -->
<script lang="ts">
  import Symbol from "../lib/Symbol.svelte";
  import { api } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import { getPref } from "../lib/prefs.svelte";
  import { brew, installPackage, loadInstalled, uninstallPackage } from "./brewState.svelte";

  let { tapName, packageName, isCask }: { tapName: string; packageName: string; isCask: boolean } = $props();

  let installing = $state(false);
  let uninstalling = $state(false);

  const installed = $derived((isCask ? brew.casks : brew.formulae).some((p) => p.name === packageName));

  async function install() {
    if (getPref("settings.general.confirmAlert")) {
      const answer = await api.showAlert(
        "informational",
        t("Install %@?", packageName),
        t("This will install %@ from the tapped repository.", packageName),
        [t("Install"), t("Cancel")],
      );
      if (answer !== 0) return;
    }
    installing = true;
    try {
      // The full name, so the package of this tap is the one installed.
      if (await installPackage(`${tapName}/${packageName}`, isCask)) await loadInstalled();
    } finally {
      installing = false;
    }
  }

  async function uninstall() {
    if (getPref("settings.general.confirmAlert")) {
      const answer = await api.showAlert(
        "warning",
        t("Uninstall %@?", packageName),
        t("This will remove %@ from your system.", packageName),
        [t("Uninstall"), t("Cancel")],
      );
      if (answer !== 0) return;
    }
    uninstalling = true;
    try {
      if (await uninstallPackage(packageName, isCask)) await loadInstalled();
    } finally {
      uninstalling = false;
    }
  }
</script>

<div class="package">
  <span class={["icon", { cask: isCask }]}>
    <Symbol name={isCask ? "shippingbox.fill" : "cube.fill"} size={12} weight="medium" />
  </span>
  <span class="name">{packageName}</span>
  <span class="spacer"></span>
  {#if installing || uninstalling}
    <span class="status"><span class="spinner" role="progressbar"></span>{installing ? t("Installing...") : t("Uninstalling...")}</span>
  {:else if installed}
    <span class="status"><span class="green"><Symbol name="checkmark.circle.fill" size={10} /></span>{t("Installed")}</span>
    <button class="red" title={t("Uninstall package")} aria-label={t("Uninstall package")} onclick={() => void uninstall()}>
      <Symbol name="trash" size={10} />
    </button>
  {:else}
    <button class="install control-capsule" onclick={() => void install()}>{t("Install")}</button>
  {/if}
</div>

<style>
  .package {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 12px;
    border-radius: 6px;
    transition: background 0.15s var(--ease);
  }
  .package:hover {
    background: color-mix(in srgb, var(--secondary-bg) 50%, transparent);
  }
  .icon {
    flex: none;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
    border-radius: 50%;
    color: var(--green);
    background: color-mix(in srgb, var(--green) 15%, transparent);
  }
  .icon.cask {
    color: var(--purple);
    background: color-mix(in srgb, var(--purple) 15%, transparent);
  }
  .name {
    font-size: var(--font-caption);
    font-weight: 500;
  }
  .spacer {
    flex: 1;
  }
  .status {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: var(--font-caption2);
    color: var(--secondary-text);
  }
  .green {
    display: flex;
    color: var(--green);
  }
  .red {
    display: flex;
    color: var(--red);
  }
  .install {
    padding: 2px 10px;
    font-size: var(--font-caption2);
    color: var(--accent);
  }
  .spinner {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    border: 2px solid color-mix(in srgb, var(--primary-text) 15%, transparent);
    border-top-color: var(--secondary-text);
    animation: spin 0.9s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
