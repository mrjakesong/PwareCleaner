<!-- The bold of a catalog text written with **…** (SwiftUI's LocalizedStringKey reads it as
     Markdown); the rest as plain text. -->
<script lang="ts">
  let { text }: { text: string } = $props();
  const parts = $derived(text.split("**"));
</script>

{#each parts as part, index (index)}{#if index % 2 === 1}<strong>{part}</strong>{:else}{part}{/if}{/each}
