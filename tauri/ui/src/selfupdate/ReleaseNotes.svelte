<!-- The notes of a release: headers bold and underlined and pictures removed, as AlinFoundation
     showed them (`Release.modifiedBody`); bold, italic, code, lists and links as on GitHub,
     where they were left as their marks ("**", "- ", "[…](…)"). Built from text pieces, never as
     HTML (see notes.ts). -->
<script lang="ts">
  import { api } from "../lib/api";
  import { notesLines, type Piece } from "./notes";
  import { REPOSITORY } from "./selfUpdate.svelte";

  let { body }: { body: string } = $props();

  const lines = $derived(notesLines(body, REPOSITORY));
</script>

{#snippet text(pieces: Piece[])}
  {#each pieces as piece, i (i)}{#if piece.link}{@const link = piece.link}<button
        class="link"
        class:bold={piece.bold}
        class:italic={piece.italic}
        class:code={piece.code}
        title={link}
        onclick={() => void api.openPath(link)}>{piece.text}</button
      >{:else}<span class:bold={piece.bold} class:italic={piece.italic} class:code={piece.code}>{piece.text}</span>{/if}{/each}
{/snippet}

<div class="notes">
  {#each lines as line, index (index)}
    {#if line.kind === "rule"}
      <hr />
    {:else if line.kind === "item"}
      <div class="item" style:margin-left="{line.level * 16}px">
        <span class="marker">{line.marker}</span>
        <p>{@render text(line.pieces)}</p>
      </div>
    {:else}
      <p class={line.kind}>{@render text(line.pieces)}</p>
    {/if}
  {/each}
</div>

<style>
  .notes {
    -webkit-user-select: none;
    user-select: none;
  }
  p {
    margin: 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .header {
    font-size: 18px;
    font-weight: 700;
    text-decoration: underline;
    margin-bottom: 1.2em;
  }
  .item {
    display: flex;
    gap: 6px;
  }
  .item p {
    flex: 1;
    min-width: 0;
  }
  .marker {
    flex: none;
  }
  .item + .header,
  p + .header,
  hr + .header {
    margin-top: 1.2em;
  }
  .quote {
    padding-left: 10px;
    border-left: 3px solid color-mix(in srgb, var(--primary-text) 20%, transparent);
  }
  hr {
    height: 1px;
    margin: 10px 0;
    border: none;
    background: color-mix(in srgb, var(--primary-text) 15%, transparent);
  }
  .bold {
    font-weight: 700;
  }
  .italic {
    font-style: italic;
  }
  span.code,
  button.code {
    padding: 0 3px;
    border-radius: 4px;
    background: color-mix(in srgb, var(--primary-text) 8%, transparent);
    font-family: ui-monospace, monospace;
    font-size: 0.92em;
  }
  p.code span {
    padding: 0;
    border-radius: 0;
    background: none;
  }
  p.code {
    padding: 0 8px;
    background: color-mix(in srgb, var(--primary-text) 8%, transparent);
  }
  .link {
    display: inline;
    color: var(--accent);
    font-size: inherit;
    font-weight: inherit;
    text-align: left;
    text-decoration: underline;
    overflow-wrap: anywhere;
    cursor: pointer;
  }
  .link.bold {
    font-weight: 700;
  }
</style>
