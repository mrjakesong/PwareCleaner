<!-- The notes of a release as AlinFoundation showed them (`Release.modifiedBody`): images
     removed, headers bold and underlined, "- [ ]" and "- [x]" as bullets, "#12" a link to the
     issue. Built from text pieces, never as HTML. -->
<script lang="ts">
  import { api } from "../lib/api";
  import { REPOSITORY } from "./selfUpdate.svelte";

  let { body }: { body: string } = $props();

  type Piece = { text: string; issue?: string };
  type Line = { header: boolean; pieces: Piece[] };

  function pieces(line: string): Piece[] {
    const result: Piece[] = [];
    let last = 0;
    for (const match of line.matchAll(/#(\d+)/g)) {
      const at = match.index ?? 0;
      if (at > last) result.push({ text: line.slice(last, at) });
      result.push({ text: match[0], issue: match[1] });
      last = at + match[0].length;
    }
    if (last < line.length) result.push({ text: line.slice(last) });
    return result;
  }

  const lines = $derived.by((): Line[] => {
    const cleaned = body.replace(/!\[.*?\]\((.*?)\)/g, "");
    return cleaned
      .split(/\r?\n/)
      .filter((line) => line.length > 0)
      .map((line) => {
        const header = /^#{1,3} /.exec(line);
        if (header) return { header: true, pieces: [{ text: line.slice(header[0].length) }] };
        const bulleted = line.includes("- [ ]") || line.includes("- [x]") ? line.replaceAll("- [x]", "•").replaceAll("- [ ]", "•") : line;
        return { header: false, pieces: pieces(bulleted) };
      });
  });
</script>

<div class="notes">
  {#each lines as line, index (index)}
    {#if line.header}
      <p class="header">{line.pieces[0]?.text}</p>
    {:else}
      <p>
        {#each line.pieces as piece, i (i)}{#if piece.issue}<button class="issue" onclick={() => void api.openPath(`${REPOSITORY}/issues/${piece.issue}`)}>{piece.text}</button>{:else}{piece.text}{/if}{/each}
      </p>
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
  .issue {
    color: var(--accent);
    text-decoration: underline;
    cursor: pointer;
  }
</style>
