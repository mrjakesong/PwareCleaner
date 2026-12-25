//! Name rules shared by the search of an app's files and the orphaned files search (port of
//! PwareCleaner/Logic/Conditions.swift and of `String.matchFormat()` in Utilities.swift).

use crate::orphan_matching::normalized;

/// Letters and digits only, lowercased, as every name of the search is compared. A text
/// without any letter or digit stays as it is, so that it never becomes an empty text that
/// every name would contain.
pub fn match_format(text: &str) -> String {
    let formatted = normalized(text);
    if formatted.is_empty() {
        text.to_string()
    } else {
        formatted
    }
}

/// True for a name made of 32 hexadecimal digits: a UUID once its dashes are taken out by
/// `match_format`. Such folders (containers of extensions, caches) never name their app.
pub fn is_uuid_formatted(name: &str) -> bool {
    name.len() == 32 && name.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Files and folders of apps whose names do not say whose they are. `bundle_id`, the words
/// and `exclude` are given in `match_format`; `include_force` and `exclude_force` are paths
/// that only count when they exist.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Condition {
    pub bundle_id: String,
    /// Words that only the app's files hold ("iphonesimulator"): an item that holds one is
    /// selected.
    pub include: Vec<String>,
    /// Words that name the app's own item only when they are its whole name: the folder
    /// "Xcode" is Xcode's, "XcodeGen" another tool's.
    pub named: Vec<String>,
    /// Words that other programs use too ("simulator"): an item that holds one is listed, not
    /// selected. They were words of `include`: "Euro Truck Simulator 2", the saved games of
    /// that game, was selected with Xcode.
    pub hints: Vec<String>,
    /// Texts made of several parts ("com.apple.dt.xcode"): looked for in the whole name.
    pub exclude: Vec<String>,
    /// Single words ("logic"): looked for in each part of a name. In the whole name, "logic"
    /// was found in "com.logi.cp-dev-mgr", a file of Logi Options+ itself.
    pub exclude_words: Vec<String>,
    pub include_force: Vec<String>,
    pub exclude_force: Vec<String>,
}

fn is_single_word(text: &str) -> bool {
    !text.is_empty() && text.chars().all(char::is_alphanumeric)
}

impl Condition {
    /// Whether the rule leaves out an item: `item_name` in `match_format`, `own_name` as written.
    pub fn excludes(&self, item_name: &str, own_name: &str) -> bool {
        self.exclude.iter().any(|w| item_name.contains(w.as_str()))
            || (!self.exclude_words.is_empty()
                && own_name
                    .split(|c: char| !c.is_alphanumeric())
                    .map(|part| part.to_lowercase())
                    .any(|part| self.exclude_words.iter().any(|w| part.contains(w.as_str()))))
    }

    fn new(bundle_id: &str, include: &[&str], exclude: &[&str], include_force: Vec<String>) -> Self {
        Condition {
            bundle_id: match_format(bundle_id),
            include: include.iter().map(|s| match_format(s)).collect(),
            exclude: exclude.iter().filter(|s| !is_single_word(s)).map(|s| match_format(s)).collect(),
            exclude_words: exclude.iter().filter(|s| is_single_word(s)).map(|s| match_format(s)).collect(),
            include_force,
            ..Default::default()
        }
    }

    fn named(self, names: &[&str]) -> Self {
        Condition { named: names.iter().map(|s| match_format(s)).collect(), ..self }
    }

    fn hints(self, words: &[&str]) -> Self {
        Condition { hints: words.iter().map(|s| match_format(s)).collect(), ..self }
    }

    /// Every word of the rule, whatever it says of the items that hold it.
    pub fn words(&self) -> impl Iterator<Item = &String> {
        self.include.iter().chain(&self.named).chain(&self.hints)
    }
}

/// The conditions of Conditions.swift, for the home folder `home`. The forced paths are
/// all given here: the caller keeps those that exist (`Condition::existing_force_paths`).
///
/// The Swift rules took every item holding a word. Only the names the app gives its files are
/// left in `include`, compared to those Homebrew lists for each app
/// (<https://formulae.brew.sh/api/cask/zoom.json> and the others, `zap` and `uninstall`); the
/// words by themselves are in `hints`.
pub fn conditions(home: &str) -> Vec<Condition> {
    let h = |p: &str| format!("{home}{p}");
    vec![
        Condition::new(
            "com.apple.dt.xcode",
            &["com.apple.dt", "iphonesimulator", "watchsimulator", "coresimulator"],
            &[
                "com.robotsandpencils.xcodesapp", "com.xcodesorg.xcodesapp", "com.oneminutegames.xcodecleaner",
                "io.hyperapp.xcodecleaner", "available-xcodes", "xcodes", "cleaner for xcode",
            ],
            vec![h("/Library/Containers/com.apple.iphonesimulator.ShareExtension")],
        )
        .named(&["xcode"])
        .hints(&["xcode", "simulator"]),
        Condition::new(
            "com.robotsandpencils.xcodesapp",
            &[],
            &["com.apple.dt.xcode", "com.oneminutegames.xcodecleaner", "io.hyperapp.xcodecleaner"],
            vec![],
        ),
        Condition::new(
            "com.xcodesorg.xcodesapp",
            &[],
            &["com.apple.dt.xcode", "com.oneminutegames.xcodecleaner", "io.hyperapp.xcodecleaner"],
            vec![],
        ),
        Condition::new(
            "io.hyperapp.xcodecleaner",
            &[],
            &["com.robotsandpencils.xcodesapp", "com.oneminutegames.xcodecleaner", "com.apple.dt.xcode", "xcodes.json"],
            vec![],
        ),
        Condition::new(
            "us.zoom.xos",
            &["us.zoom", "com.zoom", "zoom.us", "zoominstall", "zoomaudiodevice", "zoomchat", "zoomclient3rd", "zoomphone", "zoomupdater"],
            &[],
            vec![],
        )
        .hints(&["zoom"]),
        Condition::new("com.brave.browser", &["com.brave", "brave-browser", "bravesoftware"], &[], vec![]).hints(&["brave"]),
        Condition::new("com.okta.mobile", &["com.okta", "group.okta", "oktaverify", "oktada"], &[], vec![]).hints(&["okta"]),
        Condition::new(
            "com.google.chrome",
            &["googlechrome", "google.keystone", "googlesoftwareupdate", "google.softwareupdate", "googleupdater"],
            &["iterm", "chromefeaturestate", "monochrome"],
            vec![],
        )
        .hints(&["google", "chrome"]),
        Condition::new("com.microsoft.edgemac", &[], &["vscode", "rdc", "appcenter", "office", "oneauth"], vec![]),
        Condition::new("com.microsoft.teams2", &[], &["office"], vec![]),
        Condition::new("org.mozilla.firefox", &["firefox"], &["thunderbird"], vec![]),
        Condition::new("org.mozilla.thunderbird", &[], &["firefox"], vec![]),
        // The Swift rule said "org.mozilla.firefox.nightly", which is no app's identifier.
        Condition::new("org.mozilla.nightly", &["firefox"], &["thunderbird"], vec![]).hints(&["mozilla"]),
        Condition::new(
            "com.logi.optionsplus",
            &["logioptions", "com.logi.cp-dev-mgr", "com.logi.lps", "logipluginservice", "logirightsight", "logiaipromptbuilder"],
            &["login", "logic"],
            vec![],
        )
        .named(&["logi"])
        .hints(&["logi"]),
        Condition::new(
            "com.microsoft.VSCode",
            &["vscode"],
            &["vscodeinsiders", "insiders"],
            vec![h("/Library/Application Support/Code/")],
        ),
        Condition::new(
            "com.microsoft.VSCodeInsiders",
            &["vscodeinsiders", "code-insiders"],
            &[],
            vec![h("/Library/Application Support/Code - Insiders/")],
        )
        .hints(&["insiders"]),
        Condition::new("com.facebook.archon.developerid", &["archon.loginhelper"], &[], vec![]),
        Condition::new("eu.exelban.stats", &[], &["video"], vec![]),
        Condition::new("me.mhaeuser.BatteryToolkit", &["memhaeuser"], &[], vec![]),
        Condition::new(
            "jetbrains",
            &[],
            &[],
            vec![
                h("/Library/Application Support/JetBrains/"),
                h("/Library/Caches/JetBrains/"),
                h("/Library/Logs/JetBrains/"),
            ],
        )
        // The Chromium of Java, in any app made with it.
        .hints(&["jcef"]),
        // ~/Library/Application Support/firestore holds the data of every app that uses
        // Firestore, a folder for each (firebase-ios-sdk, Firestore/core/src/local/leveldb_opener.cc).
        Condition::new("company.thebrowser.Browser", &[], &[], vec![h("/Library/Application Support/Arc/"), h("/Library/Caches/Arc/")])
            .hints(&["firestore"]),
        // The folders of two browsers, where 1Password puts the file of its extension.
        Condition::new("com.1password.1password", &[], &[], vec![]).hints(&["waveboxapp", "sidekick"]),
        Condition::new("com.now.gg.BlueStacks", &["bst_boost_interprocess"], &[], vec![]),
        Condition::new("com.electron.sdm", &["strongdm"], &[], vec![]),
        // The identifier of any Electron app not yet given its own (electron, BRANDING.json).
        Condition::new("com.github.githubclient", &[], &[], vec![]).hints(&["com.github.electron"]),
        // The instruments installed with Native Access stay in use without it.
        Condition::new("com.native-instruments.nativeaccess", &["native-instruments.ntkdaemon"], &[], vec![])
            .hints(&["comnative", "nativeinstruments"]),
    ]
}

impl Condition {
    /// The forced paths that exist, as Conditions.swift keeps them (`fileExists`).
    pub fn existing_force_paths(&self, exists: &dyn Fn(&str) -> bool) -> Condition {
        let keep = |paths: &[String]| paths.iter().filter(|p| exists(p)).cloned().collect();
        Condition { include_force: keep(&self.include_force), exclude_force: keep(&self.exclude_force), ..self.clone() }
    }
}

/// System files and folders that the search of an app's files leaves out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkipCondition {
    pub skip_prefix: Vec<String>,
    pub allow_prefixes: Vec<String>,
    pub skip_paths: Vec<String>,
}

pub fn skip_conditions(home: &str) -> Vec<SkipCondition> {
    let s = |list: &[&str]| list.iter().map(|x| x.to_string()).collect();
    vec![SkipCondition {
        skip_prefix: s(&["mobiledocuments", "reminders", "dsstore", "comapplepasswordmanager"]),
        allow_prefixes: s(&[
            "comappleconfigurator", "comappledt", "comappleiwork", "comapplesfsymbols", "comappletestflight",
            "comapplesharedfilelist", "comapplelssharedfilelist",
        ]),
        skip_paths: vec![
            format!("{home}/.Trash"),
            "/Library/SystemExtensions".into(),
            "/System/Volumes/Preboot/Cryptexes/App/System/Library/CoreServices/PasswordManagerBrowserExtensionHelper.app/Contents/MacOS/PasswordManagerBrowserExtensionHelper".into(),
            format!("{home}/Library/Application Support/Chromium/NativeMessagingHosts/com.apple.passwordmanager.json"),
            format!("{home}/Library/Application Support/Google/Chrome/NativeMessagingHosts/com.apple.passwordmanager.json"),
        ],
    }]
}

/// Library subfolders left out of the deep (depth 2) search: macOS folders that never hold
/// the files of another app.
pub const SKIP_DEEP_SEARCH: &[&str] = &[
    // Core System
    "Apple", "Audio", "Bluetooth", "ColorSync", "Components", "CoreAnalytics",
    "CoreMediaIO", "DirectoryServices", "Filesystems", "GPUBundles", "Graphics",
    "KernelCollections", "OSAnalytics", "OpenDirectory", "Sandbox", "Security",
    "SystemExtensions", "SystemMigration", "SystemProfiler", "StagedDriverExtensions",
    "StagedExtensions", "StartupItems",
    // User Data & System Services
    "Accessibility", "Accounts", "AppleMediaServices", "Assistant", "Assistants",
    "Autosave Information", "Biome", "Calendars", "CallServices", "CloudStorage",
    "Contacts", "Cookies", "DataAccess", "DataDeliveryServices", "DoNotDisturb",
    "DuetExpertCenter", "Finance", "FinanceBackup", "FrontBoard", "GameKit",
    "GroupContainersAlias", "HomeKit", "IdentityServices", "IntelligencePlatform",
    "Intents", "KeyboardServices", "LanguageModeling", "LockdownMode", "Mail",
    "MediaAnalysis", "Messages", "Metadata", "Mobile Documents", "MobileDevice",
    "News", "Passes", "PersonalizationPortrait", "Photos", "PrivateCloudCompute",
    "Reminders", "ResponseKit", "Safari", "SafariSafeBrowsing", "SafariSandboxBroker",
    "ScreenRecordings", "StatusKit", "Suggestions", "SyncedPreferences", "Translation",
    "UnifiedAssetFramework", "Weather", "homeenergyd", "studentd",
    // Development/System Tools
    "Developer", "Perl", "Ruby", "Java", "Python", "Catacomb", "InstallerSandboxes",
    "Trial", "Updates", "Staging", "ContainerManager", "Daemon Containers",
    // Additional System Directories
    "ColorPickers", "Colors", "Compositions", "Contextual Menu Items", "Documentation",
    "DriverExtensions", "Favorites", "FontCollections", "Fonts", "Image Capture",
    "Input Methods", "Jupyter", "Keyboard", "Keyboard Layouts", "Keychains",
    "Managed Preferences", "PDF Services", "Printers", "QuickLook", "Receipts",
    "Screen Savers", "ScriptingAdditions", "Scripts", "Sharing", "Shortcuts",
    "Sounds", "Speech", "Spelling", "Spotlight", "User Pictures", "User Template",
    "Video", "WebServer", "Workflows",
    // Apple service bundles (com.apple.*)
    "com.apple.AppleMediaServices", "com.apple.WatchListKit", "com.apple.aiml.instrumentation",
    "com.apple.appleaccountd", "com.apple.bluetooth.services.cloud", "com.apple.bluetoothuser",
    "com.apple.familycircled", "com.apple.iTunesCloud", "com.apple.internal.ck",
];

/// Words that keep a file or folder out of the orphaned files search when its name
/// (in `match_format`) contains one of them. (The Swift list says "ds_store", which a name
/// in `match_format` never contains; "dsstore" is what it meant.)
pub const SKIP_REVERSE: &[&str] = &[
    "apple", "temporary", "btserver", "proapps", "scripteditor", "ilife", "livefsd", "siritoday", "addressbook",
    "animoji", "appstore", "askpermission", "callhistory", "clouddocs", "diskimages", "dock", "facetime",
    "fileprovider", "instruments", "knowledge", "mobilesync", "syncservices", "homeenergyd", "icloud", "icdd",
    "networkserviceproxy", "familycircle", "geoservices", "installation", "passkit", "sharedimagecache", "desktop",
    "mbuseragent", "swiftpm", "baseband", "coresimulator", "photoslegacyupgrade", "photosupgrade", "siritts", "ipod",
    "globalpreferences", "apmanalytics", "apmexperiment", "avatarcache", "byhost", "contextstoreagent",
    "mobilemeaccounts", "mobiledocuments", "mobile", "intentbuilderc", "loginwindow", "momc", "replayd",
    "sharedfilelistd", "clang", "audiocomponent", "csexattrcryptoservice", "livetranscriptionagent",
    "sandboxhelper", "statuskitagent", "betaenrollmentd", "contentlinkingd", "diagnosticextensionsd", "gamed",
    "heard", "homed", "itunescloudd", "lldb", "mds", "mediaanalysisd", "metrickitd", "mobiletimerd", "proactived",
    "ptpcamerad", "studentd", "talagent", "watchlistd", "apptranslocation", "xcrun", "dsstore", "caches",
    "crashreporter", "trash", "pwarecleaner", "amsdatamigratortool", "arfilecache", "assistant", "chromium",
    "cloudkit", "webkit", "databases", "diagnostic", "cache", "gamekit", "homebrew", "logi", "microsoft", "mozilla",
    "sync", "google", "sentinel", "hexnode", "sentry", "tvappservices", "reminders", "pbs", "notarytool",
    "differentialprivacy", "storeassetd", "webpush", "storedownloadd", "fsck", "crash", "python", "discrecording",
    "photossearch", "pylint", "jamf", "scopedbookmarkagent", "anonymous", "identifier", "isolated", "nobackup",
    "privacypreservingmeasurement", "symbols", "stickersd", "privatecloudcomputed", "tipsd", "controlcenter",
    "contactsd", "staticcheck", "index", "segment", "sparkle", "summaryevents", "launchdarkly", "identityservicesd",
    "embeddedbinaryvalidationutility", "aaprofilepicture", "minilauncher", "jna", "automator", "locationaccessstored",
    "spotlight", "cef", "isworkflow",
];

/// Vendor words of `SKIP_REVERSE` that do not hide Group Containers: there, the check of
/// the installed apps' teams already keeps the containers of apps still installed, and the
/// word would hide every container of an uninstalled app of the vendor.
pub const VENDOR_WORDS_ALLOWED_IN_GROUP_CONTAINERS: &[&str] = &[
    "microsoft", "google", "mozilla", "logi", "jamf", "hexnode", "sentry", "chromium", "sparkle", "launchdarkly",
    "segment", "python",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn match_format_keeps_letters_and_digits_lowercased() {
        assert_eq!(match_format("com.Microsoft.VSCode"), "commicrosoftvscode");
        assert_eq!(match_format("Code - Insiders"), "codeinsiders");
        assert_eq!(match_format("Café 2"), "café2");
        assert_eq!(match_format("bst_boost_interprocess"), "bstboostinterprocess");
    }

    #[test]
    fn match_format_never_returns_an_empty_text() {
        assert_eq!(match_format("..."), "...");
        assert_eq!(match_format(""), "");
    }

    #[test]
    fn uuid_without_dashes_is_recognized() {
        assert!(is_uuid_formatted(&match_format("6F9619FF-8B86-D011-B42D-00C04FC964FF")));
        assert!(!is_uuid_formatted("6f9619ff8b86d011b42d00c04fc964f"));
        assert!(!is_uuid_formatted("zf9619ff8b86d011b42d00c04fc964ff"));
    }

    #[test]
    fn conditions_are_formatted_like_the_swift_list() {
        let list = conditions("/Users/me");
        assert_eq!(list.len(), 26);
        let vscode = list.iter().find(|c| c.bundle_id == "commicrosoftvscode").unwrap();
        assert_eq!(vscode.include, ["vscode"]);
        assert_eq!(vscode.include_force, ["/Users/me/Library/Application Support/Code/"]);
        let bluestacks = list.iter().find(|c| c.bundle_id == "comnowggbluestacks").unwrap();
        assert_eq!(bluestacks.include, ["bstboostinterprocess"]);
    }

    #[test]
    fn single_words_are_left_out_part_by_part() {
        let list = conditions("/Users/me");
        let logi = list.iter().find(|c| c.bundle_id == "comlogioptionsplus").unwrap();
        assert_eq!(logi.exclude_words, ["login", "logic"]);
        assert!(logi.excludes("comappleloginwindow", "com.apple.loginwindow"));
        assert!(logi.excludes("logicpro", "Logic Pro"));
        assert!(!logi.excludes("comlogicpdevmgr", "com.logi.cp-dev-mgr"));
        let xcodes = list.iter().find(|c| c.bundle_id == "comrobotsandpencilsxcodesapp").unwrap();
        assert_eq!(xcodes.exclude.len(), 3);
        assert!(xcodes.excludes("comappledtxcodebuild", "com.apple.dt.xcodebuild"));
        let code = list.iter().find(|c| c.bundle_id == "commicrosoftvscode").unwrap();
        assert!(code.excludes("codeinsiders", "Code - Insiders"));
        assert!(code.excludes("commicrosoftvscodeinsiders", "com.microsoft.VSCodeInsiders"));
    }

    #[test]
    fn forced_paths_that_do_not_exist_are_dropped() {
        let list = conditions("/Users/me");
        let jetbrains = list.iter().find(|c| c.bundle_id == "jetbrains").unwrap();
        let kept = jetbrains.existing_force_paths(&|p: &str| p.contains("/Caches/"));
        assert_eq!(kept.include_force, ["/Users/me/Library/Caches/JetBrains/"]);
    }

    #[test]
    fn skip_lists_have_no_duplicate() {
        for list in [SKIP_REVERSE, SKIP_DEEP_SEARCH] {
            let mut sorted = list.to_vec();
            sorted.sort_unstable();
            sorted.dedup();
            assert_eq!(sorted.len(), list.len());
        }
    }

    #[test]
    fn vendor_words_are_all_in_the_skip_list() {
        assert!(VENDOR_WORDS_ALLOWED_IN_GROUP_CONTAINERS.iter().all(|w| SKIP_REVERSE.contains(w)));
    }
}
