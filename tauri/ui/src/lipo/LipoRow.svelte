<!-- One app of the Lipo page (LipoAppRowView of Views/LipoView/LipoView.swift): selection
     circle, icon and name, size, share saved, and the bytes thinning would save. -->
<script lang="ts">
  import CircleCheckbox from "../lib/CircleCheckbox.svelte";
  import Markdown from "../lib/Markdown.svelte";
  import { iconURL, type AppRow } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import { percent, type Estimate } from "./lipoList";

  let {
    app,
    selected,
    estimate,
    savingsText,
    ontoggle,
  }: { app: AppRow; selected: boolean; estimate: Estimate | undefined; savingsText: string; ontoggle: () => void } = $props();

  const share = $derived(percent(app, estimate));
</script>

<div class="line">
  <CircleCheckbox checked={selected} label={app.name} {ontoggle} />
  <div class="box">
    <img class="icon" src={iconURL(app.path, 20)} alt="" width="20" height="20" />
    <span class="name">{app.name}</span>
    <span class="divider"></span>
    <span class="caption" title={t("Full app size")}>{app.sizeText}</span>
    <span class="divider"></span>
    {#if estimate && app.size > 0 && estimate.savings > 0}
      <span class="footnote"><Markdown text={t("**%lld%%** savings", share)} /></span>
    {/if}
    <span class="spacer"></span>
    {#if estimate === undefined}
      <span class="caption">{t("Calculating...")}</span>
    {:else if estimate.savings > 0}
      <span class="green" title={t("Potential savings from bundle thinning")}>{savingsText}</span>
    {:else}
      <span class="caption" title={t("No savings available from bundle thinning")}>{t("0 bytes")}</span>
    {/if}
  </div>
</div>

<style>
  .line {
    display: flex;
    align-items: center;
    gap: 15px;
  }
  .box {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 16px;
    border-radius: 8px;
    background: var(--secondary-bg);
  }
  .icon {
    flex: none;
  }
  .name {
    font-size: var(--font-title3);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 0;
  }
  .divider {
    flex: none;
    width: 1px;
    align-self: stretch;
    background: color-mix(in srgb, var(--primary-text) 15%, transparent);
  }
  .caption {
    font-size: var(--font-caption);
    color: var(--secondary-text);
    white-space: nowrap;
  }
  .footnote {
    font-size: var(--font-footnote, 11px);
    color: var(--secondary-text);
    white-space: nowrap;
  }
  .spacer {
    flex: 1;
  }
  .green {
    color: var(--green);
    white-space: nowrap;
  }
</style>
