<!-- An SF Symbol (`Image(systemName:)`), drawn by macOS and tinted with the current colour. -->
<script lang="ts" module>
  const sizes = new Map<string, { width: number; height: number }>();
</script>

<script lang="ts">
  import { symbolURL } from "./api";

  let {
    name,
    size = 13,
    weight = "regular",
    label = undefined,
  }: { name: string; size?: number; weight?: string; label?: string | undefined } = $props();

  const url = $derived(symbolURL(name, size, weight));
  let measured = $state<{ width: number; height: number } | undefined>(undefined);

  $effect(() => {
    const current = url;
    const known = sizes.get(current);
    if (known) {
      measured = known;
      return;
    }
    const image = new Image();
    image.onload = () => {
      // Drawn at three times the size (ui_assets.rs).
      const found = { width: image.naturalWidth / 3, height: image.naturalHeight / 3 };
      sizes.set(current, found);
      if (current === url) measured = found;
    };
    image.src = current;
  });
</script>

<span
  class="symbol"
  role={label ? "img" : undefined}
  aria-label={label}
  aria-hidden={label ? undefined : "true"}
  style:width="{measured?.width ?? size}px"
  style:height="{measured?.height ?? size}px"
  style:mask-image={`url("${url}")`}
></span>

<style>
  .symbol {
    display: inline-block;
    flex: none;
    vertical-align: middle;
    background-color: currentColor;
    mask-size: 100% 100%;
    mask-repeat: no-repeat;
  }
</style>
