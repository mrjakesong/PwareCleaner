use super::*;
use std::collections::HashMap;

/// Packages and attributes given by the test.
#[derive(Default)]
struct Fake {
    packages: Vec<String>,
    attributes: HashMap<(String, String), Vec<u8>>,
}

impl Inspector for Fake {
    fn is_package(&self, path: &str) -> bool {
        self.packages.iter().any(|p| p == path)
    }
    fn xattr(&self, path: &str, name: &str) -> Option<Vec<u8>> {
        self.attributes.get(&(path.to_string(), name.to_string())).cloned()
    }
}

fn options() -> Options {
    Options {
        include_subfolders: true,
        include_hidden_files: false,
        case_sensitive: false,
        search_type: SearchType::FilesAndFolders,
        exclude_system_folders: true,
    }
}

fn temp(name: &str) -> String {
    let dir = std::env::temp_dir().join(format!("pware-file-search-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.to_string_lossy().into_owned()
}

fn make(root: &str, files: &[&str]) {
    for file in files {
        let path = format!("{root}/{file}");
        if let Some(folder) = file.strip_suffix('/') {
            std::fs::create_dir_all(format!("{root}/{folder}")).unwrap();
        } else {
            std::fs::create_dir_all(Path::new(&path).parent().unwrap()).unwrap();
            std::fs::write(&path, b"12345").unwrap();
        }
    }
}

fn search(root: &str, filters: &[Filter], options: Options, inspector: &Fake) -> Vec<String> {
    let matcher = Matcher::new(filters, options.case_sensitive).unwrap();
    let stop = AtomicBool::new(false);
    let mut found = Vec::new();
    Search::new(&matcher, options, inspector, &stop).run(root, &mut |f| found.push(f.path[root.len() + 1..].to_string()));
    found.sort();
    found
}

fn unread(root: &str) -> (Vec<String>, Unread) {
    let (matcher, stop, mut found) = (Matcher::new(&[], false).unwrap(), AtomicBool::new(false), Vec::new());
    let unread = Search::new(&matcher, options(), &Fake::default(), &stop).run(root, &mut |f| found.push(f.name));
    found.sort();
    (found, unread)
}

/// Root reads everything (the tests run as root in a container): nothing to check there.
#[test]
fn the_folders_that_cannot_be_read_are_told() {
    use std::os::unix::fs::PermissionsExt;
    let root = temp("unread");
    make(&root, &["open/a.txt", "closed/b.txt", "named/c.txt", "named/d.txt"]);
    let mode = |folder: &str, mode| std::fs::set_permissions(format!("{root}/{folder}"), std::fs::Permissions::from_mode(mode)).unwrap();
    assert_eq!(unread(&root).1, Unread::default());
    mode("closed", 0);
    // Its names can be read, not what they are.
    mode("named", 0o444);
    if std::fs::read_dir(format!("{root}/closed")).is_err() {
        let (found, unread_ones) = unread(&root);
        assert_eq!(found, ["a.txt", "closed", "named", "open"]);
        let mut paths = unread_ones.paths;
        paths.sort();
        assert_eq!((unread_ones.count, paths), (2, vec![format!("{root}/closed"), format!("{root}/named")]));
        // The folder searched itself.
        assert_eq!(unread(&format!("{root}/closed")).1.paths, [format!("{root}/closed")]);
    }
    mode("closed", 0o755);
    mode("named", 0o755);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_folder_that_is_gone_is_not_told_and_the_list_is_short() {
    assert_eq!(unread("/no/such/folder").1, Unread::default());
    let mut unread = Unread::default();
    let refused = std::io::Error::from(ErrorKind::PermissionDenied);
    unread.add("/a", &std::io::Error::from(ErrorKind::NotADirectory));
    assert_eq!(unread.count, 0);
    for i in 0..Unread::LISTED + 10 {
        unread.add(&format!("/{i}"), &refused);
        unread.add(&format!("/{i}"), &refused);
    }
    assert_eq!((unread.count, unread.paths.len()), (Unread::LISTED + 10, Unread::LISTED));
}

fn name(mode: NameMode, value: &str) -> Filter {
    Filter::Name { mode, value: value.into() }
}

#[test]
fn walk_options_and_system_folders() {
    let root = temp("walk");
    make(&root, &["a.txt", "dev/project/main.rs", ".hidden/inside.txt", "docs/.secret", "Photo.JPG"]);
    let fake = Fake::default();
    // A "dev" folder of a folder that is not a macOS disk is searched (Swift left it out).
    assert_eq!(search(&root, &[], options(), &fake), ["Photo.JPG", "a.txt", "dev", "dev/project", "dev/project/main.rs", "docs"]);
    let hidden = Options { include_hidden_files: true, ..options() };
    assert_eq!(search(&root, &[], hidden, &fake).len(), 9);
    let top = Options { include_subfolders: false, ..options() };
    assert_eq!(search(&root, &[], top, &fake), ["Photo.JPG", "a.txt", "dev", "docs"]);
    let files = Options { search_type: SearchType::FilesOnly, ..options() };
    assert_eq!(search(&root, &[], files, &fake), ["Photo.JPG", "a.txt", "dev/project/main.rs"]);
    let folders = Options { search_type: SearchType::FoldersOnly, ..options() };
    assert_eq!(search(&root, &[], folders, &fake), ["dev", "dev/project", "docs"]);

    // On a macOS disk the system folders at its top are left out, and Users comes first.
    let disk = temp("disk");
    make(&disk, &["System/Library/x", "Users/me/a.txt", "Library/b.txt", "usr/bin/ls", "Applications/"]);
    assert!(is_macos_root(&disk));
    let matcher = Matcher::new(&[], false).unwrap();
    let stop = AtomicBool::new(false);
    let mut order = Vec::new();
    Search::new(&matcher, options(), &fake, &stop).run(&disk, &mut |f| order.push(f.path[disk.len() + 1..].to_string()));
    assert_eq!(order[..3], ["Users", "Users/me", "Users/me/a.txt"]);
    assert!(!order.iter().any(|p| p.starts_with("System") || p.starts_with("usr")));
    assert!(order.contains(&"Applications".to_string()) && order.contains(&"Library/b.txt".to_string()));
    let all = Options { exclude_system_folders: false, ..options() };
    assert!(search(&disk, &[], all, &fake).contains(&"usr/bin/ls".to_string()));

    // Stop ends the search.
    let stop = AtomicBool::new(true);
    let mut count = 0;
    Search::new(&matcher, options(), &fake, &stop).run(&disk, &mut |_| count += 1);
    assert_eq!(count, 0);
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&disk);
}

#[test]
fn name_filters() {
    let root = temp("names");
    make(&root, &["Report.pdf", "report-old.PDF", "notes.txt", "Café.md", "Cafe\u{301}2.md"]);
    let fake = Fake::default();
    assert_eq!(search(&root, &[name(NameMode::Contains, "report")], options(), &fake), ["Report.pdf", "report-old.PDF"]);
    let sensitive = Options { case_sensitive: true, ..options() };
    assert_eq!(search(&root, &[name(NameMode::Contains, "report")], sensitive, &fake), ["report-old.PDF"]);
    assert_eq!(search(&root, &[name(NameMode::DoesntContain, "report")], options(), &fake).len(), 3);
    assert_eq!(search(&root, &[name(NameMode::StartsWith, "NOTES")], options(), &fake), ["notes.txt"]);
    assert_eq!(search(&root, &[name(NameMode::EndsWith, ".pdf")], options(), &fake).len(), 2);
    assert_eq!(search(&root, &[name(NameMode::Equals, "notes.TXT")], options(), &fake), ["notes.txt"]);
    // é in one character or in two is the same letter, as in Swift.
    assert_eq!(search(&root, &[name(NameMode::StartsWith, "café")], options(), &fake).len(), 2);
    assert_eq!(search(&root, &[name(NameMode::Regex, r"^report.*\.pdf$")], options(), &fake), ["Report.pdf", "report-old.PDF"]);
    assert_eq!(search(&root, &[name(NameMode::Regex, r"^report")], sensitive, &fake), ["report-old.PDF"]);
    // Every filter must match.
    assert_eq!(search(&root, &[name(NameMode::Contains, "report"), name(NameMode::Contains, "old")], options(), &fake), ["report-old.PDF"]);
    // An invalid expression is refused instead of matching nothing.
    assert!(Matcher::new(&[name(NameMode::Regex, "(")], false).is_err());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn extension_size_date_filters() {
    let root = temp("other");
    make(&root, &["a.jpg", "b.PNG", "c.txt", ".zshrc", "big/"]);
    std::fs::write(format!("{root}/big.bin"), vec![0u8; 3000]).unwrap();
    let fake = Fake::default();
    let hidden = Options { include_hidden_files: true, ..options() };
    let ext = |mode, value: &str| Filter::Extension { mode, value: value.into() };
    assert_eq!(search(&root, &[ext(ExtensionMode::Includes, "jpg, .png")], options(), &fake), ["a.jpg", "b.PNG"]);
    assert_eq!(search(&root, &[ext(ExtensionMode::Excludes, "jpg,png,txt")], hidden, &fake), [".zshrc", "big", "big.bin"]);
    assert_eq!(extension(".zshrc"), "");
    assert_eq!(extension("archive.tar.gz"), "gz");
    assert_eq!(extension("name."), "");

    let size = |mode, value, max| Filter::Size { mode, value, max };
    // Folders match no size filter (their size was taken as 0).
    assert_eq!(search(&root, &[size(SizeMode::LessThan, 10, None)], options(), &fake), ["a.jpg", "b.PNG", "c.txt"]);
    assert_eq!(search(&root, &[size(SizeMode::GreaterThan, 2000, None)], options(), &fake), ["big.bin"]);
    assert_eq!(search(&root, &[size(SizeMode::Between, 5, 3000.into())], options(), &fake).len(), 4);
    assert_eq!(search(&root, &[size(SizeMode::Between, 5, None)], options(), &fake).len(), 0);
    assert_eq!(search(&root, &[size(SizeMode::Equals, 3000, None)], options(), &fake), ["big.bin"]);

    // Whole days: the files were just written, so today is between, after yesterday, before
    // tomorrow.
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs_f64();
    let day = 86_400.0;
    let date = |mode, start, end| Filter::Date { mode, start, end };
    assert_eq!(search(&root, &[date(DateMode::ModifiedBetween, now - day, now + day)], options(), &fake).len(), 5);
    assert_eq!(search(&root, &[date(DateMode::ModifiedAfter, now - 2.0 * day, now - day)], options(), &fake).len(), 5);
    assert_eq!(search(&root, &[date(DateMode::ModifiedAfter, now - day, now + day)], options(), &fake).len(), 0);
    assert_eq!(search(&root, &[date(DateMode::ModifiedBefore, now + day, now + 2.0 * day)], options(), &fake).len(), 5);
    assert_eq!(search(&root, &[date(DateMode::ModifiedBefore, now - day, now)], options(), &fake).len(), 0);
    let _ = std::fs::remove_dir_all(&root);
}

fn plist_bytes(value: plist::Value) -> Vec<u8> {
    let mut data = Vec::new();
    value.to_writer_binary(&mut data).unwrap();
    data
}

#[test]
fn kind_tags_comment_filters() {
    let root = temp("attributes");
    make(&root, &["App.app/Contents/Info.plist", "folder/", "file.txt", "alias", "tagged.txt"]);
    #[cfg(unix)]
    std::os::unix::fs::symlink(format!("{root}/file.txt"), format!("{root}/link")).unwrap();
    let mut fake = Fake { packages: vec![format!("{root}/App.app")], ..Fake::default() };
    let mut finder_info = vec![0u8; 32];
    finder_info[8] = 0x80;
    fake.attributes.insert((format!("{root}/alias"), FINDER_INFO_ATTRIBUTE.into()), finder_info);
    let tags = plist::Value::Array(vec!["Work\n6".into(), "Rouge\n6".into(), "Projet".into()]);
    fake.attributes.insert((format!("{root}/tagged.txt"), TAGS_ATTRIBUTE.into()), plist_bytes(tags));
    fake.attributes.insert((format!("{root}/file.txt"), COMMENT_ATTRIBUTE.into()), plist_bytes("Facture Avril".into()));
    let top = Options { include_subfolders: false, ..options() };

    let kind = |mode| Filter::Kind { mode };
    assert_eq!(search(&root, &[kind(KindMode::Package)], top, &fake), ["App.app"]);
    assert_eq!(search(&root, &[kind(KindMode::Folder)], top, &fake), ["folder"]);
    assert_eq!(search(&root, &[kind(KindMode::File)], top, &fake), ["alias", "file.txt", "link", "tagged.txt"]);
    assert_eq!(search(&root, &[kind(KindMode::Alias)], top, &fake), ["alias", "link"]);

    assert_eq!(parse_tags(&plist_bytes(plist::Value::Array(vec!["Red\n6".into()]))), ["Red"]);
    let tag = |mode, value: &str| Filter::Tags { mode, value: value.into() };
    assert_eq!(search(&root, &[tag(TagMode::HasTag, "work")], top, &fake), ["tagged.txt"]);
    // "Has tag" is one tag, commas included.
    assert!(search(&root, &[tag(TagMode::HasTag, "work, rouge")], top, &fake).is_empty());
    assert_eq!(search(&root, &[tag(TagMode::HasAnyOfTags, "x, rouge")], top, &fake), ["tagged.txt"]);
    assert!(search(&root, &[tag(TagMode::HasAllOfTags, "work, x")], top, &fake).is_empty());
    assert_eq!(search(&root, &[tag(TagMode::HasAllOfTags, "work,projet")], top, &fake), ["tagged.txt"]);
    assert_eq!(search(&root, &[tag(TagMode::DoesntHaveTag, "work")], top, &fake).len(), 5);

    let comment = |mode, value: &str| Filter::Comment { mode, value: value.into() };
    assert_eq!(search(&root, &[comment(CommentMode::Contains, "facture")], top, &fake), ["file.txt"]);
    let sensitive = Options { case_sensitive: true, ..top };
    assert!(search(&root, &[comment(CommentMode::Contains, "facture")], sensitive, &fake).is_empty());
    assert_eq!(search(&root, &[comment(CommentMode::Equals, "facture avril")], top, &fake), ["file.txt"]);
    assert_eq!(search(&root, &[comment(CommentMode::IsEmpty, "")], top, &fake).len(), 5);
    assert_eq!(search(&root, &[comment(CommentMode::DoesntContain, "avril")], top, &fake).len(), 5);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn filters_come_from_the_page() {
    let filters: Vec<Filter> = serde_json::from_str(
        r#"[{"kind":"name","mode":"doesntContain","value":"x"},{"kind":"size","mode":"between","value":1,"max":2},
            {"kind":"date","mode":"createdAfter","start":0,"end":86400},{"kind":"kind","mode":"package"},
            {"kind":"tags","mode":"hasAnyOfTags","value":"a,b"},{"kind":"comment","mode":"isEmpty","value":""},
            {"kind":"extension","mode":"excludes","value":"jpg"}]"#,
    )
    .unwrap();
    assert_eq!(filters.len(), 7);
    assert_eq!(filters[1], Filter::Size { mode: SizeMode::Between, value: 1, max: Some(2) });
    let options: Options = serde_json::from_str(
        r#"{"includeSubfolders":true,"includeHiddenFiles":false,"caseSensitive":false,"searchType":"foldersOnly","excludeSystemFolders":true}"#,
    )
    .unwrap();
    assert_eq!(options.search_type, SearchType::FoldersOnly);
    assert!(is_hidden(".git", 0) && is_hidden("Library", 0x8000) && !is_hidden("Library", 0));
}
