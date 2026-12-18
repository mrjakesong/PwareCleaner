<!-- One file of the list (port of FileDetailsItem in Views/FilesView/FilesView.swift): its box,
     icon, name with its badges, path with chevrons, and size. A click on the name or the path
     shows the file in the Finder; a right click opens its menu. -->
<script lang="ts">
  import CircleCheckbox from "../lib/CircleCheckbox.svelte";
  import Symbol from "../lib/Symbol.svelte";
  import { api, folderIconURL, iconURL, type FileRow } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import { popupAt } from "../lib/menu";
  import InfoButton from "./InfoButton.svelte";

  let {
    file,
    selected,
    ontoggle,
    onunlink,
  }: { file: FileRow; selected: boolean; ontoggle: () => void; onunlink: (file: FileRow) => void } = $props();

  const parts = $derived(file.path.split("/").filter((p) => p !== ""));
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

  function showMenu(event: MouseEvent) {
    const name = (file.path.split("/").pop() ?? "").replace(/\.app$/, "");
    popupAt(event, [
      ...(file.path.endsWith(".app")
        ? [{ text: t("Open %@", name), action: () => void api.openPath(file.path) }, { separator: true as const }]
        : []),
      { text: t("Copy Path"), action: () => void api.copyText(file.path) },
      { text: t("View in Finder"), action: () => void api.revealInFinder(file.path) },
      ...(file.associated ? [{ text: t("Unlink File"), action: () => onunlink(file) }] : []),
    ]);
  }
</script>

<div class="item" role="listitem" oncontextmenu={showMenu}>
  <span class="box" class:disabled={file.inTrash}>
    <CircleCheckbox checked={selected} label={file.name} ontoggle={() => !file.inTrash && ontoggle()} />
  </span>

  <img class="icon" src={file.iconPath ? iconURL(file.iconPath, 30) : folderIconURL(30)} alt="" width="30" height="30" />

  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div class="text" role="button" tabindex="-1" onclick={() => void api.revealInFinder(file.path)}>
    <div class="title-line">
      <span class="name" title={file.path.split("/").pop()}>{file.name}</span>
      {#if file.nested}
        <InfoButton
          text={t("Application file is nested within subdirectories. To prevent deleting incorrect folders, PwareCleaner will leave these alone. You may manually delete the remaining folders if required.")}
        />
      {/if}
      {#if file.badge}
        <span class="badge" title={t(badges[file.badge].help)}><Symbol name={badges[file.badge].icon} size={11} /></span>
      {/if}
      {#if file.warning}
        <span class="warning" title={t(warnings[file.warning].help)}>
          <Symbol name="exclamationmark.triangle.fill" size={13} label={t(warnings[file.warning].label)} />
        </span>
      {/if}
      {#if file.associated}
        <span class="badge"><Symbol name="link" size={11} /></span>
      {/if}
    </div>
    <div class="path" title={file.path}>
      {#each parts as part, index (index)}
        <span class="part">{part}</span>
        {#if index < parts.length - 1}
          <span class="chevron"><Symbol name="chevron.right" size={8} /></span>
        {/if}
      {/each}
    </div>
  </div>

  <span class="size monospaced-digits">{file.sizeText}</span>
</div>

<style>
  .item {
    display: flex;
    align-items: center;
    gap: 15px;
    padding: 8px 0;
  }
  .box.disabled {
    opacity: 0.4;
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
