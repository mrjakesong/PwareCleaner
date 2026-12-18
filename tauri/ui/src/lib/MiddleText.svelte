<!-- One line of text cut in the middle when too long (`.lineLimit(1).truncationMode(.middle)`):
     the start shrinks with an ellipsis, the end stays whole. -->
<script lang="ts">
  let { text, tail = 30 }: { text: string; tail?: number } = $props();

  const cut = $derived(Math.max(0, text.length - Math.min(tail, Math.floor(text.length / 3))));
</script>

<span class="middle" title={text}><span class="head">{text.slice(0, cut)}</span><span class="tail">{text.slice(cut)}</span></span>

<style>
  .middle {
    display: flex;
    min-width: 0;
    max-width: 100%;
    white-space: pre;
  }
  .head {
    flex: 0 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .tail {
    flex: none;
  }
</style>
