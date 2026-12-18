<!-- One orphaned item (port of ZombieFileDetailsItem in Views/ZombieView/ZombieView.swift): its
     box, icon, name with its badges ("Safe to delete" among them), path with chevrons, and
     size. A click on the name or the path shows it in the Finder; a right click opens its
     menu (Open, Copy Path, View in Finder, Link To, Exclude). -->
<script lang="ts">
  import CircleCheckbox from "../lib/CircleCheckbox.svelte";
  import Symbol from "../lib/Symbol.svelte";
  import { api, folderIconURL, iconURL, type AppRow, type OrphanRow } from "../lib/api";
  import { language, t } from "../lib/i18n.svelte";
  import { popupAt, type MenuEntry } from "../lib/menu";
  import { daysSince, isSafeOrphan } from "./orphanList";

  let {
    row,
    selected,
    apps,
    safeDays,
    now,
    ontoggle,
    onlink,
    onexclude,
  }: {
    row: OrphanRow;
    selected: boolean;
    apps: AppRow[];
    safeDays: number;
    now: number;
    ontoggle: () => void;
    /** Ties the item to the app (true) or unties it (false). */
    onlink: (appPath: string, link: boolean) => void;
    onexclude: () => void;
  } = $props();

  const parts = $derived(row.path.split("/").filter((p) => p !== ""));
  const fileName = $derived(parts[parts.length - 1] ?? row.path);
  const safe = $derived(isSafeOrphan(row, safeDays, now));
  const badges = {
    container: { icon: "shippingbox.fill", help: "Container" },
    script: { icon: "applescript.fill", help: "Application Script" },
    plist: { icon: "doc.badge.gearshape.fill", help: "Plist File" },
  } as const;
  const warnings = {
    personal: {
      label: "Personal folder: not selected automatically, check before deleting",
      help: "This item is in a personal folder (Documents, Desktop, home…). It may contain your own files, so it is not selected automatically. Check its contents before selecting it.",
    },
    loose: {
      label: "Found by Spotlight in another app's files: not selected automatically",
      help: "Only Spotlight found this item, because its content or details mention the app. It lies among the files of another app, so it is not selected automatically. Check before selecting it.",
    },
    shared: {
      label: "Shared app data: not selected automatically",
      help: "This is a Group Container: data shared by apps of the same developer. No installed app claims it, but it is not selected automatically. Check before selecting it.",
    },
  } as const;

  /** `SafeOrphanBadge.helpText`. */
  function safeHelp(): string {
    const last = (row.activity.lastActivity ?? 0) * 1000;
    const date = new Intl.DateTimeFormat(language(), { dateStyle: "medium" }).format(new Date(last));
    let text = t("No activity for %lld days (last on %@).", daysSince(row.activity, now), date);
    if (!row.activity.includesReads) {
      text += "\n" + t("Based on modification dates only: this disk does not record every read.");
    }
    return text;
  }

  function showMenu(event: MouseEvent) {
    const entries: MenuEntry[] = [];
    if (row.path.endsWith(".app")) {
      entries.push({ text: t("Open %@", fileName.replace(/\.app$/, "")), action: () => void api.openPath(row.path) }, { separator: true });
    }
    entries.push(
      { text: t("Copy Path"), action: () => void api.copyText(row.path) },
      { text: t("View in Finder"), action: () => void api.revealInFinder(row.path) },
      { separator: true },
      {
        text: t("Link To"),
        submenu: apps.map((app) => {
          const linked = row.linkedApp === app.path;
          return { text: app.name, checked: linked, action: () => onlink(app.path, !linked) };
        }),
      },
      { text: t("Exclude"), action: onexclude },
    );
    void popupAt(event, entries);
  }
</script>

<div class="item" role="listitem" oncontextmenu={showMenu}>
  <CircleCheckbox checked={selected} label={row.name} {ontoggle} />

  <img class="icon" src={row.iconPath ? iconURL(row.iconPath, 30) : folderIconURL(30)} alt="" width="30" height="30" />

  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div class="text" role="button" tabindex="-1" onclick={() => void api.revealInFinder(row.path)}>
    <div class="title-line">
      <span class="name" title={fileName}>{row.name}</span>
      {#if row.badge}
        <span class="badge" title={t(badges[row.badge].help)}><Symbol name={badges[row.badge].icon} size={11} /></span>
      {/if}
      {#if row.warning}
        <span class="warning" title={t(warnings[row.warning].help)}>
          <Symbol name="exclamationmark.triangle.fill" size={13} label={t(warnings[row.warning].label)} />
        </span>
      {/if}
      {#if safe}
        <span class="safe" title={safeHelp()}>
          <Symbol name="checkmark.seal.fill" size={13} label={t("Safe to delete")} />
        </span>
      {/if}
    </div>
    <div class="path" title={row.path}>
      {#each parts as part, index (index)}
        <span class="part">{part}</span>
        {#if index < parts.length - 1}
          <span class="chevron"><Symbol name="chevron.right" size={8} /></span>
        {/if}
      {/each}
    </div>
  </div>

  <span class="size monospaced-digits">{row.sizeText}</span>
</div>

<style>
  .item {
    display: flex;
    align-items: center;
    gap: 15px;
    padding: 8px 0;
  }
  .icon {
    flex: none;
    width: 30px;
    height: 30px;
    object-fit: contain;
    border-radius: 8px;
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 5px;
    cursor: default;
  }
  .title-line {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
  .name {
    font-size: var(--font-title3);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    text-decoration-line: underline;
    text-decoration-color: transparent;
    text-decoration-thickness: 1.5px;
    text-underline-offset: 3px;
    transition: text-decoration-color 0.35s var(--ease);
  }
  .text:hover .name {
    text-decoration-color: color-mix(in srgb, var(--primary-text) 50%, transparent);
  }
  .badge {
    display: flex;
    color: color-mix(in srgb, var(--primary-text) 50%, transparent);
  }
  .warning {
    display: flex;
    color: var(--orange);
  }
  .safe {
    display: flex;
    color: var(--green);
  }
  .path {
    display: flex;
    align-items: center;
    gap: 4px;
    min-width: 0;
    overflow: hidden;
    font-size: var(--font-footnote);
    color: var(--secondary-text);
  }
  .part {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 0;
    flex: 0 1 auto;
  }
  .chevron {
    display: flex;
    flex: none;
    color: var(--primary-text);
  }
</style>
