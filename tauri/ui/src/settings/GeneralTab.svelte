<!-- Settings › General (port of Views/Settings/General.swift and Protection.swift):
     functionality, protection, search sensitivity, orphaned files, Sentinel, the Finder
     extension and the command line. -->
<script lang="ts">
  import { onMount } from "svelte";
  import Symbol from "../lib/Symbol.svelte";
  import { api, iconURL, type ProtectedApp, type SystemSettings } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import { getPref, jsonFromBytes, pref } from "../lib/prefs.svelte";
  import InfoButton from "../files/InfoButton.svelte";
  import GroupBox from "./GroupBox.svelte";
  import PopUpButton from "./PopUpButton.svelte";
  import SettingRow from "./SettingRow.svelte";
  import Toggle from "./Toggle.svelte";

  const brew = pref("settings.general.brew");
  const confirmAlert = pref("settings.general.confirmAlert");
  const oneShot = pref("settings.general.oneshot");
  const loadUpdates = pref("settings.updater.loadOnStartup");
  const protectRunning = pref("settings.protection.runningApps");
  const showProtected = pref("settings.protection.showProtected");
  const sensitivity = pref("settings.general.searchSensitivity");
  const deepAlertShown = pref("settings.general.deepLevelAlertShown");
  const searchTextContent = pref("settings.general.searchTextContent");
  const safeDays = pref("settings.orphans.safeAfterDays");

  let system = $state<SystemSettings | null>(null);
  let protectedApps = $state<ProtectedApp[]>([]);

  type Unit = "Minutes" | "Hours" | "Days";
  /** `SudoCacheTimeout`: 5 minutes unless set. */
  let timeout = $state(
    jsonFromBytes<{ value: number; unit: Unit }>(getPref("settings.general.sudoCacheTimeout"), { value: 5, unit: "Minutes" }),
  );
  function saveTimeout(value: number, unit: Unit) {
    timeout = { value, unit };
    void api.prefsSetJsonData("settings.general.sudoCacheTimeout", timeout);
  }
  function unitName(unit: Unit, value: number): string {
    const one = value === 1;
    if (unit === "Minutes") return one ? t("Minute") : t("Minutes");
    if (unit === "Hours") return one ? t("Hour") : t("Hours");
    return one ? t("Day") : t("Days");
  }

  const LEVELS = [
    {
      title: "Strict",
      color: "var(--orange)",
      description:
        "Exact string matches only for app name, bundle ID, and entitlements. Most conservative, recommended as default choice.",
    },
    {
      title: "Enhanced",
      color: "var(--green)",
      description: "Everything in Strict plus partial string matches. May find a few unrelated files in some cases.",
    },
    {
      title: "Deep",
      color: "var(--red)",
      description:
        "Everything in Enhanced plus adds company name and team identifier. Searches file contents, metadata, Finder comments, and files created by the app. Most comprehensive cleanup, finds all resources associated with the app and the developer, even other apps they create.",
    },
  ] as const;
  const level = $derived(LEVELS[sensitivity.value] ?? LEVELS[0]);

  function changeSensitivity(value: number) {
    sensitivity.value = value;
    if (value === 2 && !deepAlertShown.value) {
      void api.showAlert("informational", t("Deep Search Level"), t(LEVELS[2].description), [t("Okay")]).then(() => {
        deepAlertShown.value = true;
      });
    }
  }

  onMount(() => {
    void api.systemSettings().then((s) => (system = s));
    void api.protectedApps().then((list) => (protectedApps = list));
  });

  /** The switch goes back to what the system says; the reason is shown. */
  async function failed(error: unknown) {
    await api.showAlert("warning", t("Error"), String(error), [t("Okay")]);
  }

  async function toggleSentinel(enable: boolean) {
    let failure: unknown = null;
    await api.setSentinel(enable).catch((e: unknown) => (failure = e));
    system = await api.systemSettings();
    if (failure !== null) await failed(failure);
  }

  async function toggleFinderExtension(enable: boolean) {
    const enabled = await api.setFinderExtension(enable);
    if (system) system = { ...system, finderExtension: enabled };
  }

  async function toggleCli(install: boolean) {
    let failure: unknown = null;
    const linked = await api.setCliLink(install).catch((e: unknown) => {
      failure = e;
      return !install;
    });
    if (system) system = { ...system, cliLink: linked };
    if (failure !== null) await failed(failure);
  }

  async function addProtected() {
    protectedApps = await api.addProtectedApps(t("Choose the apps to protect"), t("Protect"));
  }

  const appName = (path: string) => (path.split("/").pop() ?? path).replace(/\.app$/, "");
</script>

<div class="tab">
  <GroupBox title={t("Functionality")}>
    <SettingRow
      icon={brew.value ? "mug.fill" : "mug"}
      title={t("Homebrew cleanup after uninstall")}
      info={t("When Homebrew cleanup is enabled, PwareCleaner will check if the app you are removing was installed via Homebrew and remove the cache to keep everything synced up.")}
    >
      <Toggle checked={brew.value} label={t("Homebrew cleanup after uninstall")} onchange={(v) => (brew.value = v)} />
    </SettingRow>
    <SettingRow
      icon={confirmAlert.value ? "exclamationmark.triangle.fill" : "exclamationmark.triangle"}
      title={t("Confirmation alerts")}
      info={t("When executing certain write actions, show an alert before proceeding.")}
    >
      <Toggle checked={confirmAlert.value} label={t("Confirmation alerts")} onchange={(v) => (confirmAlert.value = v)} />
    </SettingRow>
    <SettingRow
      icon={oneShot.value ? "scope" : "circlebadge"}
      title={t("Close after uninstall")}
      info={t("When this mode is enabled, clicking the Uninstall button to remove an app will also close PwareCleaner right after.\nThis only affects PwareCleaner when it is opened via external means, like Sentinel Trash Monitor, Finder extension or a Deep Link.\nThis allows for single use of the app for a quick uninstall. When PwareCleaner is opened normally, this setting is ignored and will work as usual.")}
    >
      <Toggle checked={oneShot.value} label={t("Close after uninstall")} onchange={(v) => (oneShot.value = v)} />
    </SettingRow>
    <SettingRow
      icon="arrow.down.circle"
      title={t("Load app updates on startup")}
      info={t("When enabled, PwareCleaner will automatically scan for app updates in the background during launch. This way, updates are ready when you open the Updater view.")}
    >
      <Toggle checked={loadUpdates.value} label={t("Load app updates on startup")} onchange={(v) => (loadUpdates.value = v)} />
    </SettingRow>
    <SettingRow
      icon="key.fill"
      title={t("Password cache timeout")}
      info={t("When running privileged Homebrew operations, PwareCleaner caches your password in the macOS Keychain for this duration to avoid repeated password prompts. Homebrew commands cannot be executed with the privileged helper tool PwareCleaner offers.")}
    >
      <div class="timeout">
        <input
          class="number"
          type="number"
          min="1"
          max="999"
          value={timeout.value}
          aria-label={t("Password cache timeout")}
          onchange={(event) => {
            const value = Math.min(999, Math.max(1, Math.round(Number(event.currentTarget.value)) || 1));
            saveTimeout(value, timeout.unit);
          }}
        />
        <span class="stepper">
          <button aria-label="+" onclick={() => timeout.value < 999 && saveTimeout(timeout.value + 1, timeout.unit)}>
            <Symbol name="chevron.up" size={8} />
          </button>
          <button aria-label="-" onclick={() => timeout.value > 1 && saveTimeout(timeout.value - 1, timeout.unit)}>
            <Symbol name="chevron.down" size={8} />
          </button>
        </span>
        <PopUpButton
          value={timeout.unit}
          label={t("Password cache timeout")}
          options={(["Minutes", "Hours", "Days"] as Unit[]).map((u) => ({ value: u, text: unitName(u, timeout.value) }))}
          onchange={(unit) => saveTimeout(timeout.value, unit)}
        />
        <button
          class="secondary clear"
          onclick={() => void api.clearPasswordCache()}
          aria-label={t("Clear cached credentials immediately")}
          title={t("Clear cached credentials immediately")}
        >
          <Symbol name="xmark.circle" size={12} />
        </button>
      </div>
    </SettingRow>
  </GroupBox>

  <GroupBox title={t("Protection")}>
    <SettingRow
      icon={protectRunning.value ? "play.circle.fill" : "play.circle"}
      title={t("Protect running apps")}
      info={t("Ask before removing the files of an app that is open. Remove Anyway asks the app to quit first. When this is off, the app is asked to quit without a question.")}
    >
      <Toggle checked={protectRunning.value} label={t("Protect running apps")} onchange={(v) => (protectRunning.value = v)} />
    </SettingRow>
    <SettingRow
      icon={showProtected.value ? "lock.open" : "lock"}
      title={t("Show protected apps")}
      info={t("Show in the app list the apps that come with macOS and the apps protected below, with a lock. Their related files can be viewed, but they cannot be removed.")}
    >
      <Toggle checked={showProtected.value} label={t("Show protected apps")} onchange={(v) => (showProtected.value = v)} />
    </SettingRow>
    <div class="protected">
      <SettingRow
        icon="lock.shield"
        title={t("Protected apps")}
        info={t("The apps of macOS are always protected. Add additional apps to keep safe below: PwareCleaner will not remove them, from the app or from the command line.")}
      >
        <button class="plain-button" onclick={() => void addProtected()} title={t("Choose apps to protect")}>
          <Symbol name="plus" size={11} />
          {t("Add…")}
        </button>
      </SettingRow>
      {#if protectedApps.length === 0}
        <p class="footnote indent">{t("No app is protected yet.")}</p>
      {:else}
        {#each protectedApps as app (app.identifier)}
          <div class="protected-app indent">
            {#if app.path}
              <img src={iconURL(app.path, 18)} alt="" width="18" height="18" />
              <span class="callout">{appName(app.path)}</span>
            {/if}
            <span class="footnote">{app.identifier}</span>
            <span class="spacer"></span>
            <button
              class="secondary"
              onclick={() => void api.removeProtectedApp(app.identifier).then((list) => (protectedApps = list))}
              aria-label={t("Stop protecting this app")}
              title={t("Stop protecting this app")}
            >
              <Symbol name="minus.circle" size={13} />
            </button>
          </div>
        {/each}
      {/if}
    </div>
  </GroupBox>

  <GroupBox>
    {#snippet header()}
      <span>{t("Search Sensitivity")}</span>
      <InfoButton
        text={t(
          "The search sensitivity level controls how strict or lenient PwareCleaner is when finding related files for an app:\n\n• Strict – %@\n\n• Enhanced – %@\n\n• Deep – %@\n\nAt levels higher than Strict it is recommended to check found files manually.",
          t(LEVELS[0].description),
          t(LEVELS[1].description),
          t(LEVELS[2].description),
        )}
      />
      <span class="spacer"></span>
      {#if sensitivity.value === 2}
        <button class="content-search" onclick={() => (searchTextContent.value = !searchTextContent.value)}>
          <span class={{ on: searchTextContent.value }}><Symbol name={searchTextContent.value ? "checkmark.circle.fill" : "circle"} size={15} /></span>
          <span class="callout secondary-text">{t("Search file content")}</span>
        </button>
      {/if}
      <span class="level" style:color={level.color}>{t(level.title)}</span>
    {/snippet}
    <div class="slider-row">
      <span class="caption2">{t("Fewer files")}</span>
      <input
        class="slider"
        type="range"
        min="0"
        max="2"
        step="1"
        value={sensitivity.value}
        style:--tint={level.color}
        style:--filled="{sensitivity.value * 50}%"
        aria-label={t("Search Sensitivity")}
        oninput={(event) => changeSensitivity(Number(event.currentTarget.value))}
      />
      <span class="caption2">{t("Most files")}</span>
    </div>
  </GroupBox>

  <GroupBox title={t("Orphaned Files")}>
    <SettingRow
      icon="checkmark.seal"
      title={t("Safe to delete after")}
      info={t("An orphaned item is marked safe when neither it nor anything inside it has been read or modified for this long. Personal folders and Group Containers are never marked safe.")}
    >
      <PopUpButton
        value={safeDays.value}
        label={t("Safe to delete after")}
        options={[30, 90, 180, 365].map((days) => ({ value: days, text: t("%lld days", days) }))}
        onchange={(days) => (safeDays.value = days)}
      />
    </SettingRow>
  </GroupBox>

  <GroupBox title={t("Sentinel Monitor")}>
    <SettingRow
      icon={system?.sentinel ? "eye.circle" : "eye.slash.circle"}
      title={t("Detect when apps are moved to Trash")}
      info={t("When applications are moved to Trash, PwareCleaner will launch and find related files and folders for deletion.")}
    >
      <Toggle checked={system?.sentinel ?? false} label={t("Detect when apps are moved to Trash")} onchange={(v) => void toggleSentinel(v)} />
    </SettingRow>
  </GroupBox>

  <GroupBox title={t("Finder Extension")}>
    <SettingRow
      icon={system?.finderExtension ? "puzzlepiece.extension.fill" : "puzzlepiece.extension"}
      title={t("Enable context menu extension for Finder")}
      info={t("Enabling this extension will allow you to right click apps in Finder to quickly uninstall them with PwareCleaner")}
    >
      {#snippet below()}
        <div class="below">
          <span class="footnote">{t("macOS only enables extensions if the main app is in Applications folder")}</span>
          <button class="plain" onclick={() => void api.openExtensionSettings()} aria-label={t("Finder Extension")} title={t("Finder Extension")}>
            <Symbol name="gear" size={11} />
          </button>
        </div>
      {/snippet}
      <Toggle checked={system?.finderExtension ?? false} label={t("Enable context menu extension for Finder")} onchange={(v) => void toggleFinderExtension(v)} />
    </SettingRow>
  </GroupBox>

  <GroupBox title={t("Command Line")}>
    <SettingRow
      icon="terminal"
      title={t("PwareCleaner CLI support")}
      info={t("Enabling the CLI will allow you to execute PwareCleaner actions from the Terminal. This will add pwarecleaner command into /usr/local/bin so it's available directly from your PATH environment variable. Try it after enabling:\n\n> pwarecleaner --help")}
    >
      {#snippet below()}
        {#if system && !system.helper}
          <span class="footnote red">{t("Helper tool needs to be enabled")}</span>
        {/if}
      {/snippet}
      <Toggle checked={system?.cliLink ?? false} label={t("PwareCleaner CLI support")} onchange={(v) => void toggleCli(v)} />
    </SettingRow>
  </GroupBox>
</div>

<style>
  .tab {
    display: flex;
    flex-direction: column;
    gap: 20px;
  }
  .timeout {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .number {
    width: 50px;
    padding: 2px 4px;
    text-align: center;
    border-radius: 5px;
    border: 1px solid color-mix(in srgb, var(--primary-text) 20%, transparent);
    background: var(--primary-bg);
    -webkit-user-select: text;
    user-select: text;
    appearance: textfield;
  }
  .number::-webkit-inner-spin-button {
    display: none;
  }
  .stepper {
    display: flex;
    flex-direction: column;
    margin-right: 4px;
  }
  .stepper button {
    display: flex;
    padding: 0 3px;
  }
  .clear {
    display: flex;
    margin-left: 5px;
  }
  .secondary {
    color: var(--secondary-text);
  }
  .protected {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .indent {
    padding-left: 36px;
  }
  .protected-app {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .protected-app button {
    display: flex;
  }
  .plain-button {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 3px 8px;
    border-radius: 6px;
    background: color-mix(in srgb, var(--primary-text) 8%, transparent);
  }
  .footnote {
    margin: 0;
    font-size: var(--font-footnote);
    color: var(--secondary-text);
  }
  .callout {
    font-size: var(--font-callout);
  }
  .secondary-text {
    color: var(--secondary-text);
  }
  .red {
    color: var(--red);
  }
  .spacer {
    flex: 1;
  }
  .content-search {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0 5px;
    color: var(--secondary-text);
  }
  .content-search .on {
    color: var(--accent);
  }
  .level {
    padding: 4px 6px;
    border-radius: 8px;
    font-size: var(--font-title3);
    font-weight: 600;
    background: var(--secondary-bg);
  }
  .slider-row {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 5px;
  }
  .caption2 {
    font-size: var(--font-caption2);
    text-transform: uppercase;
    color: var(--secondary-text);
  }
  .slider {
    flex: 1;
    height: 4px;
    appearance: none;
    border-radius: 2px;
    background: linear-gradient(to right, var(--tint) var(--filled), color-mix(in srgb, var(--primary-text) 15%, transparent) var(--filled));
  }
  .slider::-webkit-slider-thumb {
    appearance: none;
    width: 20px;
    height: 20px;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 0.5px 3px rgb(0 0 0 / 0.35);
  }
  .below {
    display: flex;
    align-items: center;
    gap: 5px;
  }
  .plain {
    display: flex;
    color: var(--primary-text);
  }
</style>
