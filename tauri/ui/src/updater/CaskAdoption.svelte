<!-- The adoption of an app by Homebrew (CaskAdoptionContentView.swift, the inline view of
     UpdateDetailView.swift for an unsupported app, and AdoptionSheetView.swift): the casks of
     Homebrew's catalogue that could be this app, a cask named by hand, and Adopt. -->
<script lang="ts">
  import Symbol from "../lib/Symbol.svelte";
  import StandardSheet from "../lib/StandardSheet.svelte";
  import { api, type AdoptableCask } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import { brewErrorText } from "../brew/brewState.svelte";

  let {
    path,
    appName,
    sheet = false,
    onclose = () => {},
    onadopted,
  }: { path: string; appName: string; sheet?: boolean; onclose?: () => void; onadopted: () => void } = $props();

  let casks = $state<AdoptableCask[]>([]);
  let searching = $state(true);
  let selected = $state<string | null>(null);
  let manual = $state("");
  let manualCask = $state<AdoptableCask | null>(null);
  let adopting = $state(false);
  let error = $state<string | null>(null);
  /** The manual entry checked last; an older answer is ignored. */
  let check = 0;

  $effect(() => {
    const current = path;
    searching = true;
    casks = [];
    selected = null;
    manual = "";
    manualCask = null;
    error = null;
    api
      .updaterMatchingCasks(current)
      .then((found) => {
        if (current !== path) return;
        casks = found;
        const only = found.length === 1 ? found[0] : undefined;
        if (only?.versionCompatible) selected = only.token;
      })
      .catch((reason: unknown) => {
        if (current === path) error = String(reason);
      })
      .finally(() => {
        if (current === path) searching = false;
      });
  });

  async function validate(token: string) {
    const current = ++check;
    if (token.length < 2) {
      manualCask = null;
      return;
    }
    const found = await api.updaterManualCask(path, token).catch(() => null);
    if (current !== check) return;
    manualCask = found;
    if (found) selected = null;
  }

  const chosen = $derived(selected !== null ? (casks.find((c) => c.token === selected) ?? null) : manualCask);
  const canAdopt = $derived(!searching && !adopting && chosen !== null && (selected !== null || manual !== ""));

  async function adopt() {
    if (!chosen) return;
    adopting = true;
    error = null;
    try {
      await api.updaterAdopt(chosen.token);
      onadopted();
    } catch (reason) {
      error = t("Failed to adopt: %@", brewErrorText(reason));
    } finally {
      adopting = false;
    }
  }

  function openLink(url: string) {
    if (/^https?:\/\//i.test(url)) void api.openPath(url);
  }
</script>

{#snippet caskList()}
  <div class="section">
    <span class="headline">{t("Casks")}</span>
    {#if casks.length === 0}
      <span class="body secondary italic">{t("No matching casks found. Try manual entry below.")}</span>
    {:else}
      <div class="casks" class:limited={sheet}>
        {#each casks as cask (cask.token)}
          <button
            class="cask"
            class:chosen={selected === cask.token}
            onclick={() => {
              selected = cask.token;
              manual = "";
              manualCask = null;
            }}
          >
            <span class="tick" class:on={selected === cask.token}>
              <Symbol name={selected === cask.token ? "checkmark.circle.fill" : "circle"} size={16} />
            </span>
            <span class="cask-texts">
              <span class="cask-name">
                <span class="headline">{cask.displayName}</span>
                {#if cask.displayName !== cask.token}<span class="caption secondary">({cask.token})</span>{/if}
              </span>
              <span class="caption">
                <span class="secondary">{t("Version:")}</span>
                <span class={cask.versionCompatible ? "green" : "orange"}>{cask.version}</span>
                {#if cask.autoUpdates}<span class="green">{t("• Auto-updates")}</span>{/if}
              </span>
              {#if cask.description}<span class="caption secondary clamp">{cask.description}</span>{/if}
              {#if cask.homepage}
                <span role="link" tabindex="-1" class="caption link" onclick={(e) => { e.stopPropagation(); openLink(cask.homepage ?? ""); }} onkeydown={() => {}}>{cask.homepage}</span>
              {/if}
            </span>
          </button>
        {/each}
      </div>
    {/if}
  </div>
{/snippet}

{#snippet manualEntry()}
  <div class="section">
    <span class="headline">{t("Manual Entry")}</span>
    <span class="caption secondary">{t("If the correct cask isn't listed above, enter the cask token manually:")}</span>
    <div class="entry">
      <input
        class="field"
        bind:value={manual}
        placeholder={t("e.g., firefox")}
        spellcheck="false"
        oninput={() => void validate(manual)}
      />
      {#if manual !== ""}
        {#if manualCask}
          <span class="green" title={t("Valid cask: %@", manualCask.displayName)}><Symbol name="checkmark.circle.fill" size={14} /></span>
        {:else if manual.length >= 2}
          <span class="red" title={t("Cask not found")}><Symbol name="xmark.circle.fill" size={14} /></span>
        {/if}
      {/if}
    </div>
  </div>
{/snippet}

{#snippet errorLine()}
  {#if error}
    <div class="error caption"><Symbol name="exclamationmark.triangle.fill" size={12} /> {error}</div>
  {/if}
{/snippet}

{#snippet searchingView()}
  <div class="searching">
    <span class="spinner" role="progressbar"></span>
    <span class="body secondary">{t("Searching for matching casks...")}</span>
  </div>
{/snippet}

{#if sheet}
  <StandardSheet title={t("Adopt %@ with Homebrew", appName)} width={700} height={600} {onclose} closable={!adopting}>
    {#snippet content()}
      <div class="sheet-content">
        <p class="body secondary">
          {t("Select a Homebrew cask to manage this app. Homebrew will adopt the existing installation without moving or duplicating files.")}
        </p>
        {#if searching}
          {@render searchingView()}
        {:else}
          {@render caskList()}
          {@render manualEntry()}
          {@render errorLine()}
        {/if}
      </div>
    {/snippet}
    {#snippet actionButtons()}
      <button class="plain" disabled={adopting} onclick={onclose}>{t("Cancel")}</button>
      <button class="prominent" disabled={!canAdopt} onclick={() => void adopt()}>{adopting ? t("Adopting...") : t("Adopt")}</button>
    {/snippet}
  </StandardSheet>
{:else}
  <div class="inline">
    <p class="body secondary padded">
      {t("This application does not have a supported installer. You may try to adopt it into Homebrew if it exists in the Cask repo.")}
    </p>
    {#if searching}
      {@render searchingView()}
    {:else}
      <div class="scroll padded">
        {@render caskList()}
        {@render errorLine()}
      </div>
      <div class="bottom padded">
        {@render manualEntry()}
        <div class="adopt-row">
          <button class="prominent" disabled={!canAdopt} onclick={() => void adopt()}>{adopting ? t("Adopting...") : t("Adopt with Homebrew")}</button>
        </div>
      </div>
    {/if}
  </div>
{/if}

<style>
  .inline {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 20px;
  }
  .padded {
    padding: 0 16px;
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 20px;
  }
  .bottom {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding-top: 16px;
    background: var(--primary-bg);
  }
  .adopt-row {
    display: flex;
    justify-content: flex-end;
  }
  .sheet-content {
    display: flex;
    flex-direction: column;
    gap: 20px;
    height: 100%;
  }
  .section {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .casks {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .casks.limited {
    max-height: 250px;
    overflow-y: auto;
  }
  .cask {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    padding: 12px;
    border-radius: 8px;
    text-align: left;
    background: color-mix(in srgb, var(--secondary-bg) 50%, transparent);
    border: 1px solid transparent;
  }
  .cask.chosen {
    background: color-mix(in srgb, var(--accent) 10%, transparent);
    border-color: color-mix(in srgb, var(--accent) 50%, transparent);
  }
  .tick {
    display: flex;
    color: var(--secondary-text);
  }
  .tick.on {
    color: var(--accent);
  }
  .cask-texts {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
  }
  .cask-name {
    display: flex;
    align-items: baseline;
    gap: 8px;
  }
  .clamp {
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .link {
    color: var(--blue);
    cursor: pointer;
  }
  .entry {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .field {
    flex: 1;
    padding: 3px 6px;
    border-radius: 5px;
    border: 1px solid color-mix(in srgb, var(--primary-text) 20%, transparent);
    background: var(--primary-bg);
    color: var(--primary-text);
    -webkit-user-select: text;
    user-select: text;
  }
  .error {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 0;
    color: var(--red);
  }
  .searching {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
  }
  .spinner {
    width: 24px;
    height: 24px;
    border-radius: 50%;
    border: 3px solid color-mix(in srgb, var(--primary-text) 15%, transparent);
    border-top-color: var(--secondary-text);
    animation: spin 0.9s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  p {
    margin: 0;
  }
  .headline {
    font-weight: 600;
  }
  .body {
    font-size: var(--font-body);
  }
  .caption {
    font-size: var(--font-caption);
  }
  .secondary {
    color: var(--secondary-text);
  }
  .italic {
    font-style: italic;
  }
  .green {
    color: var(--green);
  }
  .orange {
    color: var(--orange);
  }
  .red {
    color: var(--red);
  }
  .prominent {
    padding: 4px 12px;
    border-radius: 6px;
    background: var(--accent);
    color: white;
  }
  .prominent:disabled,
  .plain:disabled {
    opacity: 0.5;
  }
  .plain {
    padding: 4px 12px;
  }
</style>
