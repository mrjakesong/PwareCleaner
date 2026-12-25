<!-- Settings › Helper (port of Views/Settings/Helper.swift): the helper on or off with its
     state in words, what it is for, and whoami (the playground). -->
<script lang="ts">
  import { onMount } from "svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import Markdown from "../lib/Markdown.svelte";
  import Symbol from "../lib/Symbol.svelte";
  import { t } from "../lib/i18n.svelte";
  import { helper, refreshHelper, setHelper } from "./helperState.svelte";
  import { api } from "../lib/api";
  import GroupBox from "./GroupBox.svelte";
  import Toggle from "./Toggle.svelte";

  // Empty until whoami answers: the Swift placeholder "Command output will display here" was
  // English only.
  let output = $state("");
  /** The logs of what was done with administrator rights, once there is one. */
  let logs = $state<string[]>([]);

  async function whoami() {
    if (helper.installed) output = await api.helperWhoamiText();
  }

  function findLogs() {
    void api.administratorLogs().then((found) => (logs = found));
  }

  onMount(() => {
    void refreshHelper().then(whoami);
    findLogs();
    // Checked again each time the window comes back to the front (didBecomeActive).
    const listening = getCurrentWindow().onFocusChanged(({ payload: focused }) => {
      if (!focused) return;
      void refreshHelper().then(whoami);
      findLogs();
    });
    return () => void listening.then((stop) => stop());
  });
</script>

<div class="tab">
  <GroupBox title={t("Management")}>
    <div class="management">
      <div class="row">
        <span class="icon"><Symbol name="key" size={20} /></span>
        <span class="callout grow">{t("Perform privileged operations seamlessly without password prompts")}</span>
        <Toggle
          checked={helper.installed}
          label={t("Perform privileged operations seamlessly without password prompts")}
          onchange={(on) => void setHelper(on ? "install" : "uninstall").then(whoami)}
        />
      </div>
      <div class="divider"></div>
      {#if helper.message}
        <p class="footnote">{t(helper.message.key, ...helper.message.args)}</p>
      {/if}
    </div>
  </GroupBox>

  <GroupBox title={t("Information")}>
    <div class="information">
      <p class="body">
        {t(
          "PwareCleaner will ask you to enter your password once to enable the helper, then all subsequent privileged operations will run without any other prompts as long as the helper stays enabled in Settings > Login Items. This authorization is all managed by macOS via SMAppService.",
        )}
      </p>
      <p class="footnote">
        <Markdown
          text={t(
            "Since **AuthorizationExecuteWithPrivileges** has been deprecated by Apple as a less secure authentication method, it has been removed from PwareCleaner and the helper tool will be the only option going forward.",
          )}
        />
      </p>
      {#if logs.length > 0}
        <div class="row">
          <span class="icon"><Symbol name="doc.text" size={15} /></span>
          <span class="callout grow">{t("What is done with administrator rights is noted in a log")}</span>
          <button class="capsule" onclick={() => logs.forEach((log) => void api.openPath(log))}>{t("View Log")}</button>
        </div>
      {/if}
    </div>
  </GroupBox>

  <div class={{ disabled: !helper.installed }}>
    <GroupBox title={t("Helper Playground")}>
      <div class="playground">
        <!-- The helper runs no shell command: this only asks it who it runs as. -->
        <span class="mono">whoami</span>
        <div class="output"><pre class="mono">{output}</pre></div>
        <p class="footnote"><Markdown text={t("**whoami** command should return 'root' if helper is running correctly.")} /></p>
      </div>
    </GroupBox>
  </div>
</div>

<style>
  .tab {
    display: flex;
    flex-direction: column;
    gap: 20px;
  }
  .management,
  .playground {
    display: flex;
    flex-direction: column;
    padding: 5px;
  }
  .row {
    display: flex;
    align-items: center;
  }
  .icon {
    display: flex;
    margin-right: 16px;
  }
  .grow {
    flex: 1;
  }
  .callout {
    font-size: var(--font-callout);
  }
  .capsule {
    flex: none;
    margin-left: 12px;
    padding: 8px 14px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--primary-text) 8%, transparent);
    color: var(--accent);
    font-size: var(--font-caption);
  }
  .divider {
    height: 1px;
    margin: 10px 0;
    background: color-mix(in srgb, var(--primary-text) 12%, transparent);
  }
  .footnote {
    margin: 0;
    font-size: var(--font-footnote);
    color: var(--secondary-text);
  }
  .information {
    display: flex;
    flex-direction: column;
    gap: 20px;
  }
  .body {
    margin: 0;
    line-height: 1.5;
  }
  .mono {
    font-family: ui-monospace, monospace;
  }
  .output {
    height: 150px;
    margin: 8px 0 5px;
    overflow-y: auto;
    border-radius: 8px;
    background: color-mix(in srgb, var(--primary-text) 5%, transparent);
  }
  .output pre {
    margin: 0;
    padding: 16px;
    color: var(--secondary-text);
    white-space: pre-wrap;
    -webkit-user-select: text;
    user-select: text;
  }
  .disabled {
    opacity: 0.5;
    pointer-events: none;
  }
</style>
