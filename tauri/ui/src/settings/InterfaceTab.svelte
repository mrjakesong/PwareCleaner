<!-- Settings › Interface (port of Views/Settings/Interface.swift and of ThemeCustomizationView in
     Style/Theme.swift): appearance, startup page and hidden pages, the five theme colours. -->
<script lang="ts">
  import Symbol from "../lib/Symbol.svelte";
  import { api } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import { getPref, jsonFromBytes, pref } from "../lib/prefs.svelte";
  import { colors, isDark } from "../lib/theme.svelte";
  import { PAGES } from "../state.svelte";
  import ColorPicker from "./ColorPicker.svelte";
  import GroupBox from "./GroupBox.svelte";
  import Popover from "./Popover.svelte";
  import PopUpButton from "./PopUpButton.svelte";
  import SettingRow from "./SettingRow.svelte";
  import Toggle from "./Toggle.svelte";
  import { hexFromHsb, hsbFromHex, isValidHex, splitColors, type HSB } from "./colors";

  const glassEffect = pref("settings.general.glassEffect");
  const animations = pref("settings.interface.animationEnabled");
  const scrollIndicators = pref("settings.interface.scrollIndicators");
  const minimalist = pref("settings.interface.minimalist");
  const multiSelect = pref("settings.interface.multiSelect");
  const greeting = pref("settings.interface.greetingEnabled");
  const badges = pref("settings.interface.badgeOverlaysEnabled");
  const startupView = pref("settings.interface.startupView");
  const darkColors = pref("settings.interface.customDarkColors");
  const lightColors = pref("settings.interface.customLightColors");

  // === Startup page and hidden pages (`PageVisibilityPopover`) ===
  let showPages = $state(false);
  const hidden = $derived(new Set(jsonFromBytes<number[]>(getPref("settings.interface.hiddenPages"), [])));
  const startupPage = $derived(PAGES.find((p) => p.id === startupView.value));

  function saveHidden(pages: Set<number>) {
    void api.prefsSetJsonData("settings.interface.hiddenPages", [...pages].sort((a, b) => a - b));
  }
  function setStartup(id: number) {
    if (hidden.has(id)) {
      const pages = new Set(hidden);
      pages.delete(id);
      saveHidden(pages);
    }
    startupView.value = id;
  }
  function toggleHidden(id: number) {
    const pages = new Set(hidden);
    if (pages.has(id)) pages.delete(id);
    else pages.add(id);
    saveHidden(pages);
  }

  // === Theme (`ThemeCustomizationView`) ===
  const SQUARES = ["Primary BG", "Secondary BG", "Primary Text", "Secondary Text", "Accent"] as const;
  /** `getCurrentColorsString`: the custom text when set, else the defaults. */
  const currentString = (dark: boolean) => (dark ? darkColors.value : lightColors.value) || colors(dark).join(", ");
  const current = $derived(colors(isDark()));

  let colorsText = $state("");
  let saved = $state(false);
  let error = $state("");
  let timer: ReturnType<typeof setTimeout> | undefined;

  // Loaded on display and when the appearance changes (`loadCurrentColors`).
  $effect(() => {
    colorsText = currentString(isDark());
    clearMessages();
  });

  function clearMessages() {
    clearTimeout(timer);
    saved = false;
    error = "";
  }
  function showSuccess() {
    clearTimeout(timer);
    error = "";
    saved = true;
    timer = setTimeout(clearMessages, 1500);
  }
  function showError(message: string) {
    clearTimeout(timer);
    saved = false;
    error = message;
    timer = setTimeout(clearMessages, 5000);
  }

  /** `saveCustomColors`: the text for the appearance shown, the other kept as it is. */
  function store(text: string) {
    if (isDark()) {
      lightColors.value = currentString(false);
      darkColors.value = text;
    } else {
      darkColors.value = currentString(true);
      lightColors.value = text;
    }
  }

  function saveColors() {
    const list = splitColors(colorsText);
    if (list.length !== 5) return showError(t("Please provide exactly 5 hex colors separated by commas."));
    const bad = list.findIndex((c) => !isValidHex(c));
    if (bad >= 0) return showError(t("Color #%lld '%@' is not a valid hex color. Use format #rrggbb", bad + 1, list[bad]));
    store(colorsText);
    showSuccess();
  }
  function copyColors() {
    void api.copyText(colorsText);
    showSuccess();
  }
  function resetColors() {
    darkColors.value = "";
    lightColors.value = "";
    colorsText = currentString(isDark());
    showSuccess();
  }

  // One colour from its square (`ClickableColorSquare`).
  let picking = $state<number | null>(null);
  let picked = $state<HSB>({ hue: 0, saturation: 1, brightness: 1 });
  function openPicker(index: number) {
    picked = hsbFromHex(current[index] ?? "#000000");
    picking = index;
  }
  function savePicked(index: number) {
    const list = splitColors(colorsText);
    const defaults = colors(isDark());
    while (list.length < 5) list.push(defaults[list.length] ?? "#000000");
    list[index] = hexFromHsb(picked);
    colorsText = list.join(", ");
    store(colorsText);
    picking = null;
  }
</script>

<div class="tab">
  <GroupBox title={t("Appearance")}>
    <SettingRow icon="cube.transparent" title={t("Glass Effect")}>
      <PopUpButton
        value={glassEffect.value}
        label={t("Glass Effect")}
        options={[
          { value: "Regular", text: t("Regular") },
          { value: "Clear", text: t("Clear.glassEffect") },
        ]}
        onchange={(v) => (glassEffect.value = v)}
      />
    </SettingRow>
    <SettingRow
      icon={animations.value ? "play" : "play.slash"}
      title={animations.value ? t("Transition animations enabled") : t("Transition animations disabled")}
    >
      <Toggle checked={animations.value} label={t("Transition animations enabled")} onchange={(v) => (animations.value = v)} />
    </SettingRow>
    <SettingRow
      icon={scrollIndicators.value ? "computermouse.fill" : "computermouse"}
      title={scrollIndicators.value ? t("Scrollbar is set to OS preference in lists") : t("Scrollbar is hidden in lists")}
    >
      <Toggle checked={scrollIndicators.value} label={t("Scrollbar is set to OS preference in lists")} onchange={(v) => (scrollIndicators.value = v)} />
    </SettingRow>
    <SettingRow
      icon={minimalist.value ? "list.dash.header.rectangle" : "list.bullet.rectangle"}
      title={minimalist.value ? t("Simple app list enabled") : t("Simple app list disabled")}
    >
      <Toggle checked={minimalist.value} label={t("Simple app list enabled")} onchange={(v) => (minimalist.value = v)} />
    </SettingRow>
    <SettingRow
      icon={multiSelect.value ? "checkmark.square.fill" : "square"}
      title={multiSelect.value ? t("Multi-select enabled in sidebar app list") : t("Multi-select disabled in sidebar app list")}
    >
      <Toggle checked={multiSelect.value} label={t("Multi-select enabled in sidebar app list")} onchange={(v) => (multiSelect.value = v)} />
    </SettingRow>
    <SettingRow
      icon={greeting.value ? "hand.raised.fill" : "hand.raised"}
      title={greeting.value ? t("Greeting enabled on main page") : t("Greeting disabled on main page")}
    >
      <Toggle checked={greeting.value} label={t("Greeting enabled on main page")} onchange={(v) => (greeting.value = v)} />
    </SettingRow>
    <SettingRow
      icon={badges.value ? "bell.badge.fill" : "bell.badge"}
      title={badges.value ? t("Badge notification overlays enabled") : t("Badge notification overlays disabled")}
    >
      <Toggle checked={badges.value} label={t("Badge notification overlays enabled")} onchange={(v) => (badges.value = v)} />
    </SettingRow>
    <SettingRow icon="arrow.uturn.forward" title={t("Startup view & page visibility")}>
      <Popover bind:open={showPages} edge="left">
        {#snippet anchor()}
          <button class="startup" onclick={() => (showPages = !showPages)} aria-expanded={showPages}>
            {#if startupPage}
              <Symbol name={startupPage.icon} size={13} />
              <span>{t(startupPage.title)}</span>
            {/if}
            <Symbol name="chevron.down" size={9} />
          </button>
        {/snippet}
        <ul class="pages">
          {#each PAGES as page (page.id)}
            {const isHidden = $derived(hidden.has(page.id))}
            {const isStartup = $derived(startupView.value === page.id)}
            {const locked = $derived(!isHidden && (PAGES.length - hidden.size <= 1 || isStartup))}
            {const help = $derived(isHidden ? t("Show page") : isStartup ? t("Cannot hide active startup page") : t("Hide page"))}
            <li class={{ faded: isHidden }}>
              <button class="choose" onclick={() => setStartup(page.id)} title={t("Set as startup page")}>
                <span class={["radio", { on: isStartup }]}>
                  <Symbol name={isStartup ? "circle.fill" : "circle"} size={13} />
                </span>
                <span class="page-icon"><Symbol name={page.icon} size={13} /></span>
                <span>{t(page.title)}</span>
              </button>
              <span class="spacer"></span>
              <button
                class={["eye", { on: !isHidden }]}
                disabled={locked}
                onclick={() => toggleHidden(page.id)}
                aria-label={help}
                title={help}
              >
                <Symbol name={isHidden ? "eye.slash.fill" : "eye.fill"} size={13} />
              </button>
            </li>
          {/each}
        </ul>
      </Popover>
    </SettingRow>
  </GroupBox>

  <GroupBox title={t("Theme")}>
    <div class="theme">
      <div class="squares">
        {#each SQUARES as name, index (name)}
          <div class="square-cell">
            <!-- Above the square and lined up with the window's edges: below, it went past the
                 bottom of the window (seen on the Mac). -->
            <Popover
              open={picking === index}
              edge="above"
              align={index < 2 ? "start" : index > 2 ? "end" : "center"}
              background={hexFromHsb(picked)}
              onclose={() => (picking = null)}
            >
              {#snippet anchor()}
                <button
                  class="swatch"
                  style:background={current[index]}
                  aria-label={t(name)}
                  onclick={() => (picking === index ? (picking = null) : openPicker(index))}
                ></button>
              {/snippet}
              <div class="picker-panel">
                <ColorPicker bind:color={picked} label={t(name)} />
                <button class="capsule accent" onclick={() => savePicked(index)}>{t("Save")}</button>
              </div>
            </Popover>
            <span class="square-name">{t(name)}</span>
          </div>
        {/each}
      </div>

      <div class="string">
        <span class="subheadline">{t("Color String")}</span>
        <div class="field">
          <input
            type="text"
            bind:value={colorsText}
            placeholder={t("Enter exactly 5 hex colors separated by commas in the order above")}
            aria-label={t("Color String")}
            spellcheck="false"
          />
          {#if saved}<span class="saved"><Symbol name="checkmark" size={11} /></span>{/if}
        </div>
      </div>

      <div class="actions">
        <div class="capsule accent">
          <button onclick={saveColors}>{t("Save")}</button>
          <span class="divider"></span>
          <button onclick={copyColors}>{t("Copy")}</button>
          <span class="divider"></span>
          <button onclick={resetColors}>{t("Reset")}</button>
        </div>
      </div>

      {#if error}<p class="error">{error}</p>{/if}
    </div>
  </GroupBox>
</div>

<style>
  .tab {
    display: flex;
    flex-direction: column;
    gap: 20px;
  }
  .startup {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .pages {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 200px;
    margin: 0;
    padding: 8px 0;
    list-style: none;
    white-space: nowrap;
  }
  .pages li {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 12px;
  }
  .pages li.faded {
    opacity: 0.5;
  }
  .choose {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: var(--font-body);
  }
  .radio {
    display: flex;
    color: var(--secondary-text);
  }
  .radio.on,
  .eye.on {
    color: var(--accent);
  }
  .page-icon {
    display: flex;
    justify-content: center;
    width: 16px;
  }
  .eye {
    display: flex;
    color: color-mix(in srgb, var(--secondary-text) 50%, transparent);
  }
  .eye:disabled {
    opacity: 0.4;
  }
  .spacer {
    flex: 1;
  }
  .theme {
    display: flex;
    flex-direction: column;
    gap: 20px;
    padding: 16px;
  }
  .squares {
    display: flex;
    justify-content: center;
    gap: 8px;
  }
  .square-cell {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    width: 80px;
  }
  .swatch {
    width: 30px;
    height: 30px;
    border-radius: 6px;
    box-shadow: inset 0 0 0 1px var(--secondary-text);
  }
  .square-name {
    font-size: var(--font-caption2);
    color: var(--secondary-text);
    text-align: center;
  }
  .picker-panel {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 16px;
    width: 340px;
    padding: 16px;
    box-sizing: border-box;
  }
  /* On the colour being edited, the button keeps a solid capsule so that it stays readable
     (accent text on a light blue was not, seen on the Mac). */
  .picker-panel .capsule {
    background: var(--secondary-bg);
    box-shadow: 0 1px 3px rgb(0 0 0 / 0.3);
  }
  .string {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .subheadline {
    font-size: var(--font-subheadline, 11px);
    font-weight: 500;
  }
  .field {
    display: flex;
    align-items: center;
  }
  .field input {
    flex: 1;
    padding: 6px 8px;
    border-radius: 6px;
    border: 1px solid color-mix(in srgb, var(--primary-text) 20%, transparent);
    background: var(--primary-bg);
    color: var(--primary-text);
    font-family: ui-monospace, monospace;
    font-size: var(--font-caption);
    -webkit-user-select: text;
    user-select: text;
  }
  .saved {
    display: flex;
    margin-left: 5px;
    color: var(--green);
  }
  .actions {
    display: flex;
    justify-content: center;
  }
  .capsule {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 14px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--primary-text) 8%, transparent);
    font-size: var(--font-caption);
  }
  .accent,
  .accent button {
    color: var(--accent);
  }
  .divider {
    width: 1px;
    height: 10px;
    background: color-mix(in srgb, var(--primary-text) 25%, transparent);
  }
  .error {
    margin: 0;
    font-size: var(--font-caption);
    color: var(--red);
  }
</style>
