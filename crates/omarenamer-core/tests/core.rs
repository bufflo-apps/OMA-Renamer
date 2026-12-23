use omarenamer_core::*;
use std::path::PathBuf;

fn tmpdir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("omarenamer-test-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn touch(dir: &PathBuf, name: &str) -> String {
    let p = dir.join(name);
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(&p, b"x").unwrap();
    p.to_string_lossy().to_string()
}

#[test]
fn rules_prefix_suffix_replace_case_extension() {
    let d = tmpdir("rules");
    let f = touch(&d, "IMG_0001.JPG");
    let entries = collect(&[f], false);
    let rules = Rules {
        prefix: "trip-".into(),
        suffix: "-edit".into(),
        find: "IMG".into(),
        replace: "photo".into(),
        case_mode: "lower".into(),
        extension: "png".into(),
        ..Default::default()
    };
    let rows = preview(&entries, &rules);
    assert_eq!(rows[0].new_name, "trip-photo_0001-edit.png");
    assert!(rows[0].changed && !rows[0].conflict && rows[0].error.is_empty());
}

#[test]
fn numbering_digits_start_step_position() {
    let d = tmpdir("num");
    let files: Vec<String> = ["a.txt", "b.txt", "c.txt"]
        .iter()
        .map(|n| touch(&d, n))
        .collect();
    let entries = collect(&files, false);
    let rules = Rules {
        numbering: true,
        number_digits: 3,
        number_start: 10,
        number_step: 5,
        number_position: "prefix".into(),
        number_separator: "-".into(),
        ..Default::default()
    };
    let rows = preview(&entries, &rules);
    let names: Vec<&str> = rows.iter().map(|r| r.new_name.as_str()).collect();
    assert_eq!(names, ["010-a.txt", "015-b.txt", "020-c.txt"]);
}

#[test]
fn date_format_tokens() {
    // 2026-12-22 12:34:56 UTC = 1797947696
    assert_eq!(format_date(1_797_947_696, "%Y-%m-%d"), "2026-12-22");
    assert_eq!(
        format_date(1_797_947_696, "%Y%m%d_%H%M%S"),
        "20261222_135456"
    );
    assert_eq!(format_date(0, "%Y-%m-%d"), "1970-01-01");
}

#[test]
fn collect_subfolders_and_dedup() {
    let d = tmpdir("collect");
    touch(&d, "top.txt");
    touch(&d, "sub/inner.txt");
    let folder = d.to_string_lossy().to_string();
    let flat = collect(&[folder.clone()], false);
    assert_eq!(flat.len(), 1);
    let deep = collect(&[folder.clone(), folder], true);
    let names: Vec<&str> = deep.iter().map(|e| e.name.as_str()).collect();
    assert!(names.contains(&"top.txt") && names.contains(&"inner.txt") && names.contains(&"sub"));
    assert_eq!(deep.len(), 4); // folder + top.txt + sub + inner.txt, no duplicates
}

#[test]
fn conflict_duplicate_and_existing_target() {
    let d = tmpdir("conflict");
    let a = touch(&d, "a.txt");
    let b = touch(&d, "b.txt");
    touch(&d, "taken.txt");
    let entries = collect(&[a, b], false);
    // both become same name -> duplicate conflict
    let rules = Rules {
        find: "a".into(),
        replace: "same".into(),
        ..Default::default()
    };
    let mut rules2 = rules.clone();
    rules2.find = "b".into();
    let rows = preview(&entries[..1], &rules);
    assert_eq!(rows[0].new_name, "same.txt");
    let both = preview(
        &entries,
        &Rules {
            prefix: String::new(),
            case_mode: "none".into(),
            find: String::new(),
            replace: String::new(),
            suffix: String::new(),
            extension: String::new(),
            ..Default::default()
        },
    );
    assert!(both.iter().all(|r| !r.changed && !r.conflict));
    // rename a.txt -> taken.txt where taken.txt exists and is not in batch
    let rules3 = Rules {
        find: "a".into(),
        replace: "taken".into(),
        ..Default::default()
    };
    let rows3 = preview(&entries[..1], &rules3);
    assert!(rows3[0].conflict);
    assert_eq!(rows3[0].error, "target exists");
    // duplicate inside batch: a->x, b->x via numbering off + replace whole stem
    let rules4 = Rules {
        find: "a".into(),
        replace: "x".into(),
        ..Default::default()
    };
    let rows4 = preview(&entries, &rules4);
    assert_eq!(rows4[0].new_name, "x.txt");
    assert!(!rows4[0].conflict); // b.txt unchanged, only one x.txt target
}

#[test]
fn apply_and_undo_roundtrip_with_swap() {
    let d = tmpdir("apply");
    let a = touch(&d, "one.txt");
    let b = touch(&d, "two.txt");
    std::fs::write(&a, b"ONE").unwrap();
    std::fs::write(&b, b"TWO").unwrap();
    let entries = collect(&[a.clone(), b.clone()], false);
    // swap names: one->two, two->one (chain inside batch, two-phase must handle)
    let mut rows = preview(&entries, &Rules::default());
    rows[0].new_name = "two.txt".into();
    rows[0].new_path = d.join("two.txt").to_string_lossy().into();
    rows[0].changed = true;
    rows[1].new_name = "one.txt".into();
    rows[1].new_path = d.join("one.txt").to_string_lossy().into();
    rows[1].changed = true;
    let mut progress_calls = 0;
    let res = apply(&rows, |_, _, _| progress_calls += 1);
    assert_eq!(res.done, 2);
    assert_eq!(res.failed, 0);
    assert_eq!(progress_calls, 2);
    assert_eq!(std::fs::read_to_string(&a).unwrap(), "TWO");
    assert_eq!(std::fs::read_to_string(&b).unwrap(), "ONE");
    // undo restores original contents
    let res2 = undo(&res.pairs, |_, _, _| {});
    assert_eq!(res2.done, 2);
    assert_eq!(std::fs::read_to_string(&a).unwrap(), "ONE");
    assert_eq!(std::fs::read_to_string(&b).unwrap(), "TWO");
}

#[test]
fn apply_skips_conflicts_and_unchanged() {
    let d = tmpdir("skip");
    let a = touch(&d, "keep.txt");
    let b = touch(&d, "move.txt");
    touch(&d, "dest.txt");
    let entries = collect(&[a, b], false);
    let rules = Rules {
        find: "move".into(),
        replace: "dest".into(),
        ..Default::default()
    };
    let rows = preview(&entries, &rules);
    assert!(rows[1].conflict);
    let res = apply(&rows, |_, _, _| {});
    assert_eq!(res.done, 0);
    assert!(d.join("move.txt").exists() && d.join("keep.txt").exists());
}

#[test]
fn conflict_duplicate_inside_batch() {
    let d = tmpdir("dup");
    let a = touch(&d, "Photo.txt");
    let b = touch(&d, "photo.txt");
    let entries = collect(&[a, b], false);
    let rules = Rules {
        case_mode: "lower".into(),
        prefix: "x-".into(),
        ..Default::default()
    };
    let rows = preview(&entries, &rules);
    assert!(rows.iter().all(|r| r.new_name == "x-photo.txt"));
    assert!(rows
        .iter()
        .all(|r| r.conflict && r.error == "duplicate target"));
}
