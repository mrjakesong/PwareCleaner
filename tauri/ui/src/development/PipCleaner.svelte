<!-- The pip packages of a Python (PipPackageCleanerView of Views/DevelopmentView.swift): the
     Python found in the user's PATH (Change picks another), Scan Packages, sort by name or
     size, selection, Uninstall, Uninstall Selected, Uninstall All, Cancel. -->
<script lang="ts">
  import { onMount } from "svelte";
  import Symbol from "../lib/Symbol.svelte";
  import { api, type PipPackage } from "../lib/api";
  import { language, t } from "../lib/i18n.svelte";
  import { popupBelow } from "../lib/menu";
  import { normalizedName, sortPip, PIP_SORTS, type PipSortId } from "./devList";

  let { scrollIndicators }: { scrollIndicators: boolean } = $props();

  let python = $state("/usr/bin/python3");
  let packages = $state<PipPackage[]>([]);
  let scanning = $state(false);
  let scanned = $state(false);
  let sizes = $state<Map<string, number> | null>(null);
  let sizeTexts = $state(new Map<number, string>());
  let selected = $state(new Set<string>());
  let busy = $state(new Set<string>());
  let sort = $state<PipSortId>("name");
  let sortButton: HTMLButtonElement | undefined = $state();
  /** The scan running; sizes of an earlier one are ignored. */
  let run = 0;

  const sortOption = $derived(PIP_SORTS.find((s) => s.id === sort) ?? PIP_SORTS[0]);
  const sizeOf = (p: PipPackage) => sizes?.get(normalizedName(p.name));
  const sorted = $derived(sortPip(packages, sort, (p) => sizeOf(p), language()));

  onMount(() => {
    api
      .detectPython()
      .then((found) => (python = found))
      .catch(() => {});
  });

  $effect(() => {
    if (!sizes) return;
    const wanted = [...new Set(sizes.values())].filter((s) => !sizeTexts.has(s));
    if (wanted.length === 0) return;
    api
      .formatSizes(wanted)
      .then((texts) => {
        const next = new Map(sizeTexts);
        wanted.forEach((size, index) => next.set(size, texts[index] ?? ""));
        sizeTexts = next;
      })
      .catch(() => {});
  });

  async function showError(message: string) {
    await api.showAlert("warning", t("Error"), message, [t("Okay")]);
  }

  async function scan() {
    const current = ++run;
    scanning = true;
    selected = new Set();
    sizes = null;
    try {
      const list = await api.pipList(python);
      if (current !== run) return;
      packages = list;
      scanned = true;
      // One run of Python for all the sizes (the Swift page ran pip once per package).
      api
        .pipSizes(python)
        .then((found) => {
          if (current === run) sizes = new Map(Object.entries(found));
        })
        .catch(() => {
          if (current === run) sizes = new Map();
        });
    } catch (error) {
      // The Swift page said "No packages found" when pip could not run.
      packages = [];
      scanned = true;
      await showError(String(error));
    } finally {
      if (current === run) scanning = false;
    }
  }

  function showSorts(event: MouseEvent) {
    event.stopPropagation();
    if (!sortButton) return;
    void popupBelow(
      sortButton,
      PIP_SORTS.map((s) => ({ text: t(s.title), action: () => (sort = s.id) })),
    );
  }

  function toggle(name: string) {
    const next = new Set(selected);
    if (next.has(name)) next.delete(name);
    else next.add(name);
    selected = next;
  }

  /** pip uninstall cannot be undone (nothing goes to the Trash): asked first, which the Swift
   * page did not do, even for Uninstall All. */
  async function uninstall(list: PipPackage[]) {
    if (list.length === 0) return;
    const names = list.map((p) => p.name).join(", ");
    const answer = await api.showAlert(
      "warning",
      t("Warning"),
      t("This will completely uninstall %@ and remove all associated files. This action cannot be undone.", names),
      [t("Okay"), t("Cancel")],
    );
    if (answer !== 0) return;
    for (const pkg of list) {
      busy = new Set(busy).add(pkg.name);
      try {
        await api.pipUninstall(python, pkg.name);
        packages = packages.filter((p) => p.name !== pkg.name);
        const next = new Set(selected);
        next.delete(pkg.name);
        selected = next;
      } catch (error) {
        await showError(t("Failed to uninstall %@: %@", pkg.name, String(error)));
      } finally {
        const next = new Set(busy);
        next.delete(pkg.name);
        busy = next;
      }
    }
  }

  async function change() {
    const chosen = await api.choosePython(t("Python:")).catch((error) => {
      void showError(t("Failed to select Python: %@", String(error)));
      return null;
    });
    if (chosen) {
      python = chosen;
      cancel();
    }
  }

  function cancel() {
    run++;
    packages = [];
    selected = new Set();
    sizes = null;
    scanned = false;
    scanning = false;
  }
</script>

<div class="cleaner">
  <div class="header">
    <span class="icon"><Symbol name="shippingbox" size={20} /></span>
    <div class="titles">
      <span class="headline">{t("Pip Packages")}</span>
      <div class="python caption">
        <span>{t("Python:")}</span>
        <span class="mono">{python}</span>
        <button class="accent" onclick={() => void change()}>{t("Change")}</button>
      </div>
    </div>
    <span class="spacer"></span>
    <button class="capsule control-capsule" disabled={scanning} onclick={() => void scan()}>
      {#if scanning}
        <span class="spinner" role="progressbar"></span>
      {:else}
        <Symbol name="arrow.clockwise" size={11} />
      {/if}
      {scanning ? t("Scanning...") : t("Scan Packages")}
    </button>
  </div>

  {#if packages.length > 0}
    <div class="list-header">
      <span class="caption strong monospaced-digits">{t("%lld packages installed", packages.length)}</span>
      <span class="spacer"></span>
      <button bind:this={sortButton} class="capsule control-capsule" title={t("Sort by %@", t(sortOption.title))} onclick={showSorts}>
        <Symbol name={sortOption.icon} size={11} />
        {t(sortOption.title)}
      </button>
      {#if selected.size > 0}
        <button class="capsule control-capsule red" onclick={() => void uninstall(packages.filter((p) => selected.has(p.name)))}>
          <Symbol name="trash" size={11} />
          {t("Uninstall Selected (%lld)", selected.size)}
        </button>
      {/if}
    </div>
    <div class="list" class:no-indicators={!scrollIndicators}>
      {#each sorted as pkg (pkg.name)}
        <div class="package">
          <button
            class="check"
            class:checked={selected.has(pkg.name)}
            role="checkbox"
            aria-checked={selected.has(pkg.name)}
            aria-label={pkg.name}
            onclick={() => toggle(pkg.name)}
          >
            <Symbol name={selected.has(pkg.name) ? "checkmark.square.fill" : "square"} size={13} />
          </button>
          <span class="name">{pkg.name}</span>
          <span class="caption">v{pkg.version}</span>
          <span class="spacer"></span>
          {#if busy.has(pkg.name)}
            <span class="spinner" role="progressbar"></span>
          {/if}
          <span class="caption">{sizes === null ? t("Calculating...") : (sizeTexts.get(sizeOf(pkg) ?? 0) ?? "")}</span>
          <button
            class="red"
            disabled={busy.has(pkg.name)}
            title={t("Uninstall %@", pkg.name)}
            aria-label={t("Uninstall %@", pkg.name)}
            onclick={() => void uninstall([pkg])}
          >
            <Symbol name="trash" size={12} />
          </button>
        </div>
      {/each}
    </div>
    <div class="bottom">
      <button class="capsule control-capsule" disabled={scanning || packages.length === 0} onclick={() => void uninstall(packages)}>
        {t("Uninstall All")}
      </button>
      <button class="capsule control-capsule" disabled={scanning} onclick={cancel}>{t("Cancel")}</button>
    </div>
  {:else if scanned}
    <span class="caption italic">{t("No packages found")}</span>
  {/if}
</div>

<style>
  .cleaner {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 16px;
    border-radius: 10px;
    background: var(--secondary-bg);
    margin-bottom: 10px;
  }
  .header,
  .list-header {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .icon {
    display: flex;
    color: var(--accent);
  }
  .titles {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }
  .headline {
    font-weight: 600;
  }
  .python {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .mono {
    font-family: ui-monospace, monospace;
  }
  .caption {
    font-size: var(--font-caption);
    color: var(--secondary-text);
  }
  .strong {
    font-weight: 600;
  }
  .italic {
    font-style: italic;
  }
  .spacer {
    flex: 1;
  }
  .accent {
    color: var(--accent);
    font-size: var(--font-caption);
  }
  .capsule {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 12px;
    font-size: var(--font-callout);
  }
  .list {
    max-height: 300px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .list.no-indicators {
    scrollbar-width: none;
  }
  .list.no-indicators::-webkit-scrollbar {
    display: none;
  }
  .package {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 6px 8px;
    border-radius: 6px;
    background: color-mix(in srgb, var(--primary-text) 5%, transparent);
  }
  .check {
    display: flex;
    color: var(--secondary-text);
  }
  .check.checked {
    color: var(--accent);
  }
  .name {
    font-size: var(--font-callout);
    font-weight: 500;
  }
  .red {
    color: var(--red);
    display: flex;
  }
  .bottom {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
  button:disabled {
    opacity: 0.5;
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
