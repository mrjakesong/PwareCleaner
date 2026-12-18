<!-- The notice at the bottom right of the main window (port of Views/Components/
     BadgeOverlay.swift), one at a time by priority: helper not installed, permissions missing,
     update available, new announcement. Each can be dismissed for the session; Settings ›
     Interface › Badge Overlays turns them off. -->
<script lang="ts">
  import Symbol from "./lib/Symbol.svelte";
  import { api } from "./lib/api";
  import { t } from "./lib/i18n.svelte";
  import { getPref } from "./lib/prefs.svelte";
  import { appState, checkPermissions } from "./state.svelte";
  import { helper } from "./settings/helperState.svelte";
  import { selfUpdate } from "./selfupdate/selfUpdate.svelte";

  type Overlay = "helper" | "permissions" | "update" | "announcement";

  let { helperChecked, onupdate, onannouncement }: { helperChecked: boolean; onupdate: () => void; onannouncement: () => void } = $props();

  let dismissed = $state<Overlay[]>([]);
  let expanded = $state(false);

  const current = $derived.by((): Overlay | null => {
    if (helperChecked && !helper.installed && !dismissed.includes("helper")) return "helper";
    if (appState.fullDiskAccess === false && !dismissed.includes("permissions")) return "permissions";
    if (selfUpdate.state.updateAvailable && !dismissed.includes("update")) return "update";
    if (selfUpdate.state.announcementAvailable && !dismissed.includes("announcement")) return "announcement";
    return null;
  });
  const shown = $derived(getPref("settings.interface.badgeOverlaysEnabled") && current !== null);

  // A new kind of notice starts folded.
  $effect(() => {
    void current;
    expanded = false;
  });

  function dismiss() {
    if (current) dismissed = [...dismissed, current];
  }
</script>

{#snippet header(icon: string, color: string, title: string)}
  <div class="head">
    <span class="icon" style:color><Symbol name={icon} size={15} /></span>
    <div class="titles">
      <strong>{title}</strong>
      {#if expanded}
        <div class="divider"></div>
        {@render details()}
      {/if}
    </div>
    <button class="dismiss" onclick={dismiss} aria-label={t("Dismiss")} title={t("Dismiss")}>
      <Symbol name="xmark.circle.fill" size={15} />
    </button>
  </div>
  <div class="divider"></div>
{/snippet}

{#snippet more()}
  <span class="spacer"></span>
  <button class="more" onclick={() => (expanded = !expanded)}>
    {expanded ? t("See less") : t("See more")}
    <Symbol name={expanded ? "chevron.up" : "chevron.down"} size={9} />
  </button>
{/snippet}

{#snippet details()}
  {#if current === "helper"}
    <p>
      {t(
        "When the helper tool was introduced March 2025, it was said that AuthorizationExecuteWithPrivileges (granting authentication via password prompt popup) would eventually be removed as it has already been deprecated by Apple. Some functionality will stop working in PwareCleaner if the helper isn't enabled going forward.",
      )}
    </p>
    <p>{t("Some of the features that require the helper:")}</p>
    <ul>
      <li>• {t("Delete system-protected files and folders")}</li>
      <li>• {t("Unload launch daemons and agents")}</li>
      <li>• {t("Manage PKG receipts and installations")}</li>
      <li>• {t("Perform updates on 3rd party apps, and more")}</li>
    </ul>
  {:else if current === "permissions"}
    <p>{t("PwareCleaner requires permissions to search all system locations comprehensively.")}</p>
    <p>{t("Missing permissions:")}</p>
    <p class="missing"><span class="red"><Symbol name="xmark.circle.fill" size={10} /></span>{t("Full Disk Access")}</p>
  {:else if current === "update"}
    <p>{t("A new version of PwareCleaner is available for download.")}</p>
  {:else if current === "announcement"}
    <p>{t("Check out the latest additions to PwareCleaner.")}</p>
  {/if}
{/snippet}

{#if shown}
  <div class="overlay" role="status">
    {#if current === "helper"}
      {@render header("exclamationmark.triangle.fill", "var(--orange)", t("Privileged Helper Not Installed!"))}
      <div class="actions">
        <button class="action" onclick={() => void api.openSettings(4)} title={t("Open Settings to enable the Privileged Helper")}>
          <Symbol name="gear" />{t("Enable Helper")}
        </button>
        {@render more()}
      </div>
    {:else if current === "permissions"}
      {@render header("lock.slash.fill", "var(--red)", t("Permissions Missing!"))}
      <div class="actions">
        <button
          class="action"
          onclick={() => void api.openPath("x-apple.systempreferences:com.apple.preference.security")}
          title={t("Open System Settings to grant permissions")}
        >
          <Symbol name="gear" />{t("Open System Settings")}
        </button>
        <button class="action grey" onclick={() => void checkPermissions()} title={t("Retry permission check")}>
          <Symbol name="arrow.clockwise" />{t("Retry")}
        </button>
        {@render more()}
      </div>
    {:else if current === "update"}
      {@render header("icloud.and.arrow.down.fill", "var(--green)", t("Update Available!"))}
      <div class="actions">
        <button class="action" onclick={onupdate} title={t("View update details and download")}>
          <Symbol name="arrow.down.circle" />{t("View Update")}
        </button>
        {@render more()}
      </div>
    {:else if current === "announcement"}
      {@render header("sparkles", "var(--purple)", t("New Feature!"))}
      <div class="actions">
        <button class="action" onclick={onannouncement} title={t("View announcement details")}>
          <Symbol name="sparkles" />{t("Learn More")}
        </button>
        {@render more()}
      </div>
    {/if}
  </div>
{/if}

<style>
  .overlay {
    position: absolute;
    right: 20px;
    bottom: 20px;
    z-index: 60;
    width: 410px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 10px;
    border-radius: 12px;
    background: color-mix(in srgb, var(--secondary-bg) 85%, transparent);
    -webkit-backdrop-filter: blur(30px);
    backdrop-filter: blur(30px);
    box-shadow: 0 8px 30px rgb(0 0 0 / 0.25);
    animation: rise 0.35s ease-out;
  }
  :global(html[data-animations="off"]) .overlay {
    animation: none;
  }
  @keyframes rise {
    from {
      opacity: 0;
      transform: translateY(20px);
    }
  }
  .head {
    display: flex;
    align-items: flex-start;
    gap: 8px;
  }
  .icon {
    display: flex;
  }
  .titles {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .titles p,
  .titles ul {
    margin: 0;
    padding: 0;
    list-style: none;
    font-size: var(--font-caption);
    color: var(--secondary-text);
  }
  .titles ul {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .missing {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .red {
    display: flex;
    color: var(--red);
  }
  .dismiss {
    display: flex;
    color: var(--secondary-text);
  }
  .divider {
    height: 1px;
    background: color-mix(in srgb, var(--primary-text) 10%, transparent);
  }
  .actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .action {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 12px;
    border-radius: 6px;
    color: white;
    background: var(--accent);
  }
  .action.grey {
    background: var(--secondary-text);
  }
  .spacer {
    flex: 1;
  }
  .more {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: var(--font-caption);
    color: var(--accent);
  }
</style>
