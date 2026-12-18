<!-- The details of the orphaned files, over the right of the page (port of
     Views/ZombieView/ZombieSidebarView.swift): total size, items ticked, and the excluded
     paths, each with the app it is linked to and a button that brings it back. A click
     anywhere else on it closes it. -->
<script lang="ts">
  import Symbol from "../lib/Symbol.svelte";
  import type { AppRow, Excluded } from "../lib/api";
  import { language, t } from "../lib/i18n.svelte";

  let {
    totalText,
    selectedCount,
    totalCount,
    excluded,
    apps,
    onrestore,
    onclose,
  }: {
    totalText: string;
    selectedCount: number;
    totalCount: number;
    excluded: Excluded[];
    apps: AppRow[];
    onrestore: (path: string) => void;
    onclose: () => void;
  } = $props();

  const sorted = $derived.by(() => {
    const collator = new Intl.Collator(language(), { sensitivity: "accent" });
    return [...excluded].sort((a, b) => collator.compare(a.path, b.path));
  });
  let hovered = $state<string | null>(null);

  const lastComponent = (path: string) => path.split("/").filter((p) => p !== "").pop() ?? path;
  /** The name of the app in the list, else its file name without ".app". */
  function appName(appPath: string): string {
    return apps.find((a) => a.path === appPath)?.name ?? lastComponent(appPath).replace(".app", "");
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="overlay" onclick={onclose}>
  <aside class="sidebar">
    <div class="sizes">
      <div class="line">
        <span>{t("Total Size:")}</span>
        <span>{totalText}</span>
      </div>
      <div class="line">
        <span>{t("Selected Items:")}</span>
        <span class="secondary monospaced-digits">{selectedCount} / {totalCount}</span>
      </div>
    </div>
    <div class="divider"></div>
    <div class="excluded">
      <h3>{t("Excluded Paths")}</h3>
      {#if excluded.length === 0}
        <p class="none">{t("No paths excluded or linked to an app")}</p>
      {:else}
        <div class="paths">
          {#each sorted as item (item.path)}
            <div class="path-row">
              <div
                class="path-text"
                role="group"
                onmouseenter={() => (hovered = item.path)}
                onmouseleave={() => (hovered = hovered === item.path ? null : hovered)}
              >
                <div class="path-title">
                  <span class="file-name">{lastComponent(item.path)}</span>
                  {#if item.appPath}
                    <span class="link"><Symbol name="link" size={9} /></span>
                    <span class="app-name">({appName(item.appPath)})</span>
                  {/if}
                </div>
                {#if hovered === item.path}
                  <span class="full-path">{item.path}</span>
                {/if}
              </div>
              <button
                class="minus"
                onclick={(event) => {
                  event.stopPropagation();
                  onrestore(item.path);
                }}
                aria-label={item.appPath ? t("Remove association and exclusion") : t("Remove from exclusion list")}
                title={item.appPath ? t("Remove association and exclusion") : t("Remove from exclusion list")}
              >
                <Symbol name="minus.circle" size={13} />
              </button>
            </div>
          {/each}
        </div>
      {/if}
    </div>
    <span class="dismiss">{t("Click to dismiss")}</span>
  </aside>
</div>

<style>
  .overlay {
    position: absolute;
    inset: 0;
    z-index: 40;
    display: flex;
    justify-content: flex-end;
    padding: 52px 20px 20px 0;
  }
  .sidebar {
    width: 280px;
    height: 100%;
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    border-radius: 20px;
    background: color-mix(in srgb, var(--secondary-bg) 70%, transparent);
    backdrop-filter: blur(30px) saturate(1.6);
    box-shadow:
      inset 0 0 0 1px color-mix(in srgb, var(--primary-text) 10%, transparent),
      0 4px 16px rgb(0 0 0 / 0.12);
  }
  :global(:root[data-scheme="light"]) .sidebar {
    box-shadow:
      inset 0 0 0 1px color-mix(in srgb, var(--primary-text) 20%, transparent),
      0 4px 16px rgb(0 0 0 / 0.08);
  }
  .sizes {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .line {
    display: flex;
    justify-content: space-between;
  }
  .secondary {
    color: var(--secondary-text);
  }
  .divider {
    height: 1px;
    flex: none;
    background: color-mix(in srgb, var(--primary-text) 10%, transparent);
  }
  .excluded {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  h3 {
    margin: 0;
    font-size: var(--font-subheadline);
    font-weight: 500;
  }
  .none {
    margin: 0;
    font-size: var(--font-caption);
    font-style: italic;
    color: var(--secondary-text);
  }
  .paths {
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .path-row {
    display: flex;
    align-items: center;
    padding: 8px;
    border-radius: 6px;
    background: color-mix(in srgb, var(--secondary-text) 10%, transparent);
  }
  .path-text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .path-title {
    display: flex;
    align-items: center;
    gap: 4px;
    min-width: 0;
  }
  .file-name {
    font-size: var(--font-caption);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .link {
    display: flex;
    color: var(--accent);
  }
  .app-name {
    font-size: var(--font-caption2);
    color: var(--secondary-text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .full-path {
    font-size: var(--font-caption2);
    color: var(--secondary-text);
    overflow-wrap: anywhere;
  }
  .minus {
    display: flex;
    flex: none;
    color: var(--red);
  }
  .dismiss {
    font-size: var(--font-caption);
    color: var(--secondary-text);
  }
</style>
