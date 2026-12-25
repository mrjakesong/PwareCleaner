<!-- `Header` of AppsListView.swift: the section name and its count in a capsule. -->
<script lang="ts">
  let { title, count, ontoggle }: { title: string; count: number; ontoggle: () => void } = $props();
</script>

<button class="header" onclick={ontoggle}>
  <span class="title">{title}</span>
  <span class={["count monospaced-digits", { wide: count > 99 }]}>{count}</span>
</button>

<style>
  .header {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    min-height: 20px;
    padding: 0 5px 5px 10px;
    text-align: left;
  }
  .title {
    opacity: 0.5;
  }
  .count {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 24px;
    height: 17px;
    margin-left: 2px;
    font-size: 10px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--primary-text) 10%, transparent);
  }
  .count.wide {
    width: 30px;
  }
</style>
