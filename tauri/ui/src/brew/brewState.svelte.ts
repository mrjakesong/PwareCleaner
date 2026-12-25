// What the sections of the Homebrew page share (port of the parts of
// Logic/Brew/HomebrewManager.swift they use): the installed packages, the taps, the
// maintenance figures, and install / uninstall with the alerts of SearchInstallSection.swift.
import { listen } from "@tauri-apps/api/event";
import { api, type BrewAvailable, type BrewError, type BrewInstalled, type BrewOutdated, type BrewTap } from "../lib/api";
import { t } from "../lib/i18n.svelte";
import { updateUndoItems } from "../appMenu";
import { getPref } from "../lib/prefs.svelte";
import { loadApps } from "../state.svelte";

export const brew = $state({
  /** null until known. */
  installed: null as boolean | null,
  prefix: "",
  /** A brew command runs (the toolbar shows Stop instead of Refresh). */
  running: false,
  formulae: [] as BrewInstalled[],
  casks: [] as BrewInstalled[],
  loadingInstalled: false,
  taps: [] as BrewTap[],
  loadingTaps: false,
  /** The installed packages with a newer version (`outdatedPackages`), by `infoKey`; null until
   * checked. */
  outdated: null as string[] | null,
  /** Installed and available versions of the outdated packages (`outdatedPackagesMap`), by
   * `infoKey`: by name alone, a formula and a cask of the same name were outdated together. */
  outdatedVersions: {} as Record<string, BrewOutdated>,
  loadingOutdated: false,
  /** What Homebrew offers (`allAvailableFormulae`, `allAvailableCasks`); null until loaded. */
  available: null as { formulae: BrewAvailable[]; casks: BrewAvailable[] } | null,
  loadingAvailable: false,
  availableError: "",
  /** Size and app of the installed packages, by `infoKey`. */
  info: {} as Record<string, { size: number; appPath: string | null }>,
  /** Packages being installed, updated or uninstalled, by `infoKey`. */
  busy: {} as Record<string, "installing" | "uninstalling">,
  /** Raised by Refresh on the Maintenance section (`maintenanceRefreshTrigger`). */
  maintenanceRefresh: 0,
  /** Raised by Refresh on the Auto Update section (`HomebrewViewShouldRefresh`). */
  autoUpdateRefresh: 0,
});

let listening = false;

/** Whether Homebrew is installed, and the Stop button kept up to date. */
export async function loadStatus(): Promise<void> {
  const status = await api.brewStatus();
  brew.installed = status.installed;
  brew.prefix = status.prefix;
  brew.running = status.running;
  if (!listening) {
    listening = true;
    await listen<boolean>("brew-running", (event) => (brew.running = event.payload));
  }
}

let installedRun = 0;

/** The installed packages, then (unless `only` names some) the outdated check of all of them
 * and their sizes; with `only`, the check and sizes of those packages alone
 * (`refreshSpecificPackages`). */
export async function loadInstalled(only: string[] | null = null): Promise<void> {
  const current = ++installedRun;
  brew.loadingInstalled = true;
  try {
    const found = await api.brewInstalled();
    if (current !== installedRun) return;
    brew.formulae = found.formulae;
    brew.casks = found.casks;
  } catch (error) {
    await api.showAlert("critical", t("Error"), brewErrorText(error), [t("Okay")]);
    return;
  } finally {
    if (current === installedRun) brew.loadingInstalled = false;
  }
  const all = [...brew.formulae, ...brew.casks];
  const chosen = only === null ? all : all.filter((p) => only.includes(p.name) || only.includes(shortName(p.name)));
  void checkOutdated(chosen, only !== null ? only.map(shortName) : null);
  void measure(chosen);
}

export function shortName(name: string): string {
  return name.split("/").pop() ?? name;
}

export function infoKey(name: string, cask: boolean): string {
  return `${cask ? "c" : "f"}:${name}`;
}

let fullCheck = 0;
let checks = 0;

/** `getOutdatedPackagesHybrid`; `replacing` names the packages whose result is replaced (all
 * when null: a newer full check wins over an older one). */
async function checkOutdated(packages: BrewInstalled[], replacing: string[] | null): Promise<void> {
  const current = replacing === null ? ++fullCheck : fullCheck;
  checks++;
  brew.loadingOutdated = true;
  try {
    const found = await api.brewOutdated(
      packages.map((p) => ({ name: p.name, isCask: p.isCask, version: p.version, tap: p.tap, tapRbPath: p.tapRbPath })),
    );
    if (replacing === null && current !== fullCheck) return;
    const next: Record<string, BrewOutdated> = replacing === null ? {} : { ...brew.outdatedVersions };
    if (replacing !== null) for (const name of replacing) for (const cask of [false, true]) delete next[infoKey(name, cask)];
    for (const item of found) next[infoKey(item.name, item.isCask)] = item;
    // Only what is still installed.
    const installed = new Set([...brew.formulae, ...brew.casks].map((p) => infoKey(p.name, p.isCask)));
    for (const key of Object.keys(next)) if (!installed.has(key)) delete next[key];
    brew.outdatedVersions = next;
    brew.outdated = Object.keys(next);
  } catch (error) {
    console.error(error);
  } finally {
    checks--;
    brew.loadingOutdated = checks > 0;
  }
}

/** Sizes and apps, by ten (`calculateSize`). */
async function measure(packages: BrewInstalled[]): Promise<void> {
  for (let index = 0; index < packages.length; index += 10) {
    const chunk = packages.slice(index, index + 10);
    const found = await api.brewPackageInfo(chunk.map((p) => ({ name: p.name, isCask: p.isCask, version: p.version }))).catch(() => null);
    if (!found) return;
    const next = { ...brew.info };
    chunk.forEach((p, i) => {
      const item = found[i];
      if (item) next[infoKey(p.name, p.isCask)] = item;
    });
    brew.info = next;
  }
}

let availableRun = 0;

/** `loadAvailablePackages`: after `brew update` with `update` (Refresh). */
export async function loadAvailable(update: boolean): Promise<void> {
  if (!update && (brew.available !== null || brew.loadingAvailable)) return;
  const current = ++availableRun;
  brew.loadingAvailable = true;
  try {
    const found = await api.brewAvailable(update);
    if (current !== availableRun) return;
    brew.available = found;
    brew.availableError = "";
  } catch (error) {
    if (current === availableRun) brew.availableError = brewErrorText(error);
  } finally {
    if (current === availableRun) brew.loadingAvailable = false;
  }
}

let tapsRun = 0;

export async function loadTaps(): Promise<void> {
  const current = ++tapsRun;
  brew.loadingTaps = true;
  try {
    const found = await api.brewTaps();
    if (current === tapsRun) brew.taps = found;
  } catch (error) {
    await api.showAlert("critical", t("Error"), brewErrorText(error), [t("Okay")]);
  } finally {
    if (current === tapsRun) brew.loadingTaps = false;
  }
}

function isBrewError(error: unknown): error is BrewError {
  return typeof error === "object" && error !== null && "kind" in error;
}

/** `HomebrewError.errorDescription`. */
export function brewErrorText(error: unknown): string {
  if (!isBrewError(error)) return String(error);
  switch (error.kind) {
    case "dependencyConflict":
      return t("Cannot uninstall %@ because it is required by: %@", error.package, error.dependents.join(", "));
    case "appAlreadyExists":
      return t("Cannot install %@ because an app already exists at: %@", error.package, error.path);
    case "formulaConflict":
      return t("Cannot install %@ because of conflicts with: %@", error.package, error.conflicts);
    case "failed":
      return error.message;
  }
}

/** Installs a package; an app already there or a conflicting formula asks to force it
 * (`handleBrewInstallError`). True when installed. */
export async function installPackage(name: string, cask: boolean): Promise<boolean> {
  try {
    await api.brewInstall(name, cask, false);
    return true;
  } catch (error) {
    if (isBrewError(error) && (error.kind === "appAlreadyExists" || error.kind === "formulaConflict")) {
      const [title, message] =
        error.kind === "appAlreadyExists"
          ? [t("App Already Exists"), t("An app already exists at %@. Would you like to force install and overwrite it?", error.path)]
          : [t("Formula Conflict"), t("Cannot install %@ because it conflicts with: %@. Would you like to force install anyway?", name, error.conflicts)];
      if ((await api.showAlert("warning", title, message, [t("Okay"), t("Cancel")])) !== 0) return false;
      try {
        await api.brewInstall(name, cask, true);
        return true;
      } catch (again) {
        await api.showAlert("critical", t("Installation Error"), brewErrorText(again), [t("Okay")]);
        return false;
      }
    }
    await api.showAlert("critical", t("Installation Error"), brewErrorText(error), [t("Okay")]);
    return false;
  }
}

/** Uninstalls a package (a cask with `--zap`, as `HomebrewUninstaller`); a formula others
 * need asks to uninstall it anyway (`handleBrewUninstallError`); Homebrew's warnings are
 * shown. True when uninstalled. */
export async function uninstallPackage(name: string, cask: boolean): Promise<boolean> {
  const done = async (ignoreDependencies: boolean) => {
    const result = await api.brewUninstall(name, cask, true, ignoreDependencies);
    void updateUndoItems();
    if (result.warnings.length > 0) {
      await api.showAlert(
        "warning",
        t("Homebrew Warnings"),
        t("%@ was uninstalled, but Homebrew reported:\n\n%@", name, result.warnings.join("\n")),
        [t("Okay")],
      );
    }
  };
  try {
    await done(false);
    return true;
  } catch (error) {
    if (isBrewError(error) && error.kind === "dependencyConflict") {
      const message = t(
        "Cannot uninstall %@ because it is required by: %@. Would you like to uninstall it anyway (ignoring dependencies)?",
        name,
        error.dependents.join(", "),
      );
      if ((await api.showAlert("warning", t("Dependency Conflict"), message, [t("Okay"), t("Cancel")])) !== 0) return false;
      try {
        await done(true);
        return true;
      } catch (again) {
        await api.showAlert("critical", t("Uninstall Error"), brewErrorText(again), [t("Okay")]);
        return false;
      }
    }
    await api.showAlert("critical", t("Uninstall Error"), brewErrorText(error), [t("Okay")]);
    return false;
  }
}

/** The installed package of a name ("user/tap/name" too). */
export function installedPackage(name: string, cask: boolean): BrewInstalled | undefined {
  const short = shortName(name);
  return (cask ? brew.casks : brew.formulae).find((p) => p.name === name || p.name === short);
}

/** The versions of an outdated package. */
export function outdatedVersions(name: string, cask: boolean): BrewOutdated | undefined {
  return brew.outdatedVersions[infoKey(name, cask)] ?? brew.outdatedVersions[infoKey(shortName(name), cask)];
}

function setBusy(name: string, cask: boolean, state: "installing" | "uninstalling" | null) {
  const next = { ...brew.busy };
  if (state === null) delete next[infoKey(name, cask)];
  else next[infoKey(name, cask)] = state;
  brew.busy = next;
}

async function confirm(always: boolean, style: "informational" | "warning", title: string, message: string, button: string): Promise<boolean> {
  if (!always && !getPref("settings.general.confirmAlert")) return true;
  return (await api.showAlert(style, title, message, [button, t("Cancel")])) === 0;
}

/** After a change: the package read again, and for a cask the app list. */
async function changed(name: string, cask: boolean) {
  await loadInstalled([name]);
  if (cask) void loadApps();
}

/** Install (the details' button always asks first, as in Swift). */
export async function install(name: string, cask: boolean, label: string, alwaysConfirm = false): Promise<void> {
  const message = t("This will install %@ using Homebrew. This may take several minutes.", label);
  if (!(await confirm(alwaysConfirm, "informational", t("Install %@?", name), message, t("Install")))) return;
  setBusy(name, cask, "installing");
  try {
    if (await installPackage(name, cask)) await changed(name, cask);
  } finally {
    setBusy(name, cask, null);
  }
}

async function upgrade(name: string, cask: boolean): Promise<boolean> {
  try {
    await api.brewUpgrade(name, cask);
    return true;
  } catch (error) {
    await api.showAlert("critical", t("Error"), brewErrorText(error), [t("Okay")]);
    return false;
  }
}

/** Update (a pinned formula is unpinned for it, then pinned again). */
export async function update(name: string, cask: boolean, label: string): Promise<void> {
  const message = t("This will upgrade %@ to the latest version using Homebrew. This may take several minutes.", label);
  if (!(await confirm(false, "informational", t("Update %@?", label), message, t("Update")))) return;
  setBusy(name, cask, "installing");
  try {
    await upgrade(name, cask);
    await changed(name, cask);
  } finally {
    setBusy(name, cask, null);
  }
}

/** Update All of the Outdated category, one after the other. */
export async function updateAll(packages: { name: string; isCask: boolean }[]): Promise<void> {
  for (const p of packages) setBusy(p.name, p.isCask, "installing");
  try {
    for (const p of packages) {
      await upgrade(p.name, p.isCask);
      setBusy(p.name, p.isCask, null);
    }
  } finally {
    for (const p of packages) setBusy(p.name, p.isCask, null);
    await loadInstalled(packages.map((p) => p.name));
    if (packages.some((p) => p.isCask)) void loadApps();
  }
}

export async function uninstall(name: string, cask: boolean, label: string): Promise<void> {
  const message = t("This will completely uninstall %@ and remove all associated files. This action cannot be undone.", label);
  if (!(await confirm(false, "warning", t("Uninstall %@?", label), message, t("Uninstall")))) return;
  setBusy(name, cask, "uninstalling");
  try {
    if (await uninstallPackage(name, cask)) await changed(name, cask);
  } finally {
    setBusy(name, cask, null);
  }
}

/** Pin or Unpin, shown at once and put back if Homebrew refuses. */
export async function togglePin(pkg: BrewInstalled): Promise<void> {
  const pinned = pkg.isPinned;
  const set = (value: boolean) => (brew.formulae = brew.formulae.map((p) => (p.name === pkg.name ? { ...p, isPinned: value } : p)));
  set(!pinned);
  try {
    await api.brewPin(pkg.name, !pinned);
  } catch (error) {
    set(pinned);
    await api.showAlert("critical", t("Error"), brewErrorText(error), [t("Okay")]);
  }
}
