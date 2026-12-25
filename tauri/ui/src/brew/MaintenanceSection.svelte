<!-- The Maintenance section (Views/Brew/MaintenanceSection.swift): Homebrew's version with Update
     Homebrew, Doctor, Cleanup with the cache size, Analytics, and Statistics. The version, the
     doctor and the cache size are checked when the section appears and on Refresh. Every
     failure the Swift section printed to the console is shown. -->
<script lang="ts">
  import { onMount, untrack } from "svelte";
  import Symbol from "../lib/Symbol.svelte";
  import { api, type BrewVersionInfo } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import { pref } from "../lib/prefs.svelte";
  import { updateUndoItems } from "../appMenu";
  import Toggle from "../settings/Toggle.svelte";
  import { brew, brewErrorText } from "./brewState.svelte";
  import DoctorSheet from "./DoctorSheet.svelte";

  const scrollIndicators = pref("settings.interface.scrollIndicators");

  let version = $state<BrewVersionInfo | null>(null);
  let checkingVersion = $state(false);
  let updating = $state(false);
  let doctorOutput = $state("");
  // Optimistic, as in Swift: healthy until the doctor says otherwise.
  let doctorHealthy = $state<boolean | null>(true);
  let checkingHealth = $state(false);
  let runningDoctor = $state(false);
  let showDoctor = $state(false);
  let cacheSize = $state(0);
  let cacheText = $state("");
  let checkingCache = $state(false);
  let cleaning = $state(false);
  let analytics = $state(false);

  async function failed(title: string, error: unknown) {
    await api.showAlert("critical", title, brewErrorText(error), [t("Okay")]);
  }

  async function loadVersion() {
    checkingVersion = true;
    try {
      version = await api.brewVersionInfo();
    } catch (error) {
      console.error(error);
    } finally {
      checkingVersion = false;
    }
  }

  async function loadCacheSize() {
    checkingCache = true;
    try {
      cacheSize = await api.brewCleanupSize();
      cacheText = (await api.formatSizes([cacheSize]))[0] ?? "";
    } catch (error) {
      console.error(error);
    } finally {
      checkingCache = false;
    }
  }

  async function doctor(showIssues: boolean) {
    const result = await api.brewDoctor();
    doctorOutput = result.output;
    doctorHealthy = result.healthy;
    if (showIssues && !result.healthy) showDoctor = true;
  }

  /** `runAllChecks`. */
  function runAllChecks() {
    if (checkingHealth || checkingVersion || checkingCache) return;
    void loadCacheSize();
    void loadVersion();
    checkingHealth = true;
    doctor(false)
      .catch((error) => {
        console.error(error);
        doctorHealthy = false;
      })
      .finally(() => (checkingHealth = false));
    api
      .brewAnalytics()
      .then((enabled) => (analytics = enabled))
      .catch(console.error);
  }

  onMount(runAllChecks);
  const refreshAtMount = untrack(() => brew.maintenanceRefresh);
  $effect(() => {
    if (brew.maintenanceRefresh !== refreshAtMount) untrack(runAllChecks);
  });

  async function update() {
    updating = true;
    try {
      await api.brewUpdate();
      await loadVersion();
    } catch (error) {
      await failed(t("Update Homebrew"), error);
    } finally {
      updating = false;
    }
  }

  async function runDoctor() {
    runningDoctor = true;
    try {
      await doctor(true);
    } catch (error) {
      await failed(t("Homebrew Doctor"), error);
    } finally {
      runningDoctor = false;
    }
  }

  async function cleanup() {
    cleaning = true;
    try {
      await api.brewCleanup();
      void updateUndoItems();
    } catch (error) {
      await failed(t("Cleanup"), error);
    } finally {
      await loadCacheSize();
      cleaning = false;
    }
  }

  async function setAnalytics(enabled: boolean) {
    // Shown at once, put back if Homebrew refuses.
    analytics = enabled;
    try {
      await api.brewSetAnalytics(enabled);
    } catch (error) {
      analytics = !enabled;
      await failed(t("Analytics"), error);
    }
  }

  const statistics = $derived([
    { value: String(brew.formulae.length), title: "Formulae", orange: false },
    { value: String(brew.casks.length), title: "Casks", orange: false },
    { value: String(brew.taps.length), title: "Taps", orange: false },
    {
      value: brew.outdated === null ? "–" : String(brew.outdated.length),
      title: "Outdated",
      orange: (brew.outdated?.length ?? 0) > 0,
    },
  ]);
</script>

<div class={["scroll", { "no-indicators": !scrollIndicators.value }]}>
  <section>
    <div class="line">
      <div class="titles">
        <div class="title-line">
          <span class="headline">{t("Homebrew Version")}</span>
          {#if checkingVersion}
            <span class="spinner small" role="progressbar"></span>
          {:else if version?.current}
            {#if version.updateAvailable}
              <span class="orange" title={t("Homebrew update available")}><Symbol name="arrow.up.circle.fill" size={12} /></span>
            {:else}
              <span class="green" title={t("Homebrew is up to date")}><Symbol name="checkmark" size={12} /></span>
            {/if}
          {/if}
        </div>
        {#if version?.current}
          <span class="version">
            {version.updateAvailable && version.latest ? `${version.current} → ${version.latest}` : version.current}
          </span>
        {:else}
          <span class="version unknown">{t("Unknown")}</span>
        {/if}
      </div>
      <span class="spacer"></span>
      <button class="capsule control-capsule accent" disabled={updating} onclick={() => void update()}>
        {#if updating}
          <span class="spinner small" role="progressbar"></span>{t("Updating...")}
        {:else}
          <Symbol name="arrow.triangle.2.circlepath" size={11} />{t("Update Homebrew")}
        {/if}
      </button>
    </div>
    <span class="caption">{t("Update Homebrew to the latest version using brew update")}</span>
  </section>

  <section>
    <div class="line">
      <div class="titles">
        <div class="title-line">
          <span class="headline">{t("Homebrew Doctor")}</span>
          {#if doctorHealthy !== null}
            <button
              class={doctorHealthy ? "green" : "red"}
              title={doctorHealthy ? t("Your Homebrew installation is healthy") : t("Click to view issues")}
              aria-label={doctorHealthy ? t("Your Homebrew installation is healthy") : t("Click to view issues")}
              onclick={() => {
                if (!doctorHealthy) showDoctor = true;
              }}
            >
              <Symbol name={doctorHealthy ? "checkmark" : "exclamationmark.octagon"} size={12} />
            </button>
          {/if}
        </div>
        <span class="caption">{t("Check for potential issues")}</span>
      </div>
      <span class="spacer"></span>
      <button class="capsule control-capsule accent" disabled={runningDoctor} onclick={() => void runDoctor()}>
        {#if runningDoctor}
          <span class="spinner small" role="progressbar"></span>{t("Running...")}
        {:else}
          <Symbol name="stethoscope" size={11} />{t("Run Doctor")}
        {/if}
      </button>
    </div>
  </section>

  <section>
    <div class="line">
      <div class="titles">
        <div class="title-line">
          <span class="headline">{t("Cleanup")}</span>
          {#if checkingCache}<span class="spinner small" role="progressbar"></span>{/if}
        </div>
        <div class="title-line caption">
          <span>{t("Cache Size:")}</span>
          {#if checkingCache}
            <span class="strong">{t("Calculating...")}</span>
          {:else}
            <span class="strong primary">{cacheText}</span>
          {/if}
        </div>
      </div>
      <span class="spacer"></span>
      <button class="capsule control-capsule red" disabled={cleaning || cacheSize === 0} onclick={() => void cleanup()}>
        {#if cleaning}
          <span class="spinner small" role="progressbar"></span>{t("Cleaning...")}
        {:else}
          <Symbol name="trash" size={11} />{t("Run Cleanup")}
        {/if}
      </button>
    </div>
    <span class="caption">{t("Removes old versions, orphaned dependencies, and all cache files including latest versions")}</span>
  </section>

  <section>
    <div class="line">
      <div class="titles">
        <span class="headline">{t("Analytics")}</span>
        <span class="caption">{analytics ? t("Analytics are enabled") : t("Analytics are disabled")}</span>
      </div>
      <span class="spacer"></span>
      <Toggle checked={analytics} label={t("Analytics")} onchange={(value) => void setAnalytics(value)} />
    </div>
    <span class="caption">{t("Homebrew collects anonymous analytics to help improve the project")}</span>
  </section>

  <section>
    <span class="headline">{t("Statistics")}</span>
    <div class="statistics">
      {#each statistics as item, index (item.title)}
        {#if index > 0}<span class="divider"></span>{/if}
        <div class="statistic">
          <span class={["value monospaced-digits", { orange: item.orange }]}>{item.value}</span>
          <span class="caption">{t(item.title)}</span>
        </div>
      {/each}
    </div>
  </section>
</div>

{#if showDoctor}
  <DoctorSheet output={doctorOutput} onclose={() => (showDoctor = false)} />
{/if}

<style>
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 20px;
    padding: 20px 20px 40px;
  }
  .scroll.no-indicators {
    scrollbar-width: none;
  }
  .scroll.no-indicators::-webkit-scrollbar {
    display: none;
  }
  section {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 16px;
  }
  .line {
    display: flex;
    align-items: center;
  }
  .titles {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .title-line {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .headline {
    font-weight: 600;
  }
  .version {
    font-size: var(--font-title3);
    font-weight: 600;
    color: var(--accent);
  }
  .version.unknown {
    font-weight: 400;
    color: var(--secondary-text);
  }
  .caption {
    font-size: var(--font-caption);
    color: var(--secondary-text);
  }
  .strong {
    font-weight: 600;
  }
  .primary {
    color: var(--primary-text);
  }
  .spacer {
    flex: 1;
  }
  .capsule {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 12px;
    font-size: var(--font-callout);
  }
  .capsule:disabled {
    opacity: 0.5;
  }
  .accent {
    color: var(--accent);
  }
  .green,
  .red,
  .orange {
    display: flex;
  }
  .green {
    color: var(--green);
  }
  .red {
    color: var(--red);
  }
  .orange {
    color: var(--orange);
  }
  .statistics {
    display: flex;
    align-items: center;
  }
  .statistic {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
  }
  .value {
    font-size: var(--font-title2);
    font-weight: 700;
  }
  .value.orange {
    display: inline;
  }
  .divider {
    width: 1px;
    height: 40px;
    background: color-mix(in srgb, var(--primary-text) 10%, transparent);
  }
  .spinner {
    width: 12px;
    height: 12px;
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
