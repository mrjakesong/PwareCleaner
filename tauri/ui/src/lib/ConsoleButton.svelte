<!-- The Console button of the toolbars (`consoleManager.showConsole.toggle()`). -->
<script lang="ts">
  import Symbol from "./Symbol.svelte";
  import { consoleState, toggleConsole } from "./console.svelte";
  import { t } from "./i18n.svelte";
</script>

<button title={t("Toggle console output")} aria-label={t("Console")} onclick={toggleConsole}>
  <Symbol name={consoleState.show ? "terminal.fill" : "terminal"} size={14} />
</button>
