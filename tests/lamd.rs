//! The package against a fake `just`: the mode a `.lamd` file gets, its comments and keys,
//! and the commands that run `just`.

use edom_core::edom_syntax::Language;
use edom_core::evil::comment::CommentSyntax;
use edom_lamd_tests::*;

#[test]
fn a_lamd_file_is_in_lamd_mode_with_dash_dash_comments_and_its_keys() {
    let mut t = Lamd::new("mode");
    let b = t.open(t.sample(), "lamd-mode");
    // Coloured by the grammar of lamd-ts-mode, which lamd-mode derives from.
    assert_eq!(t.s.editor.buffer_language(b), Some(Language::Lamd));
    assert_eq!(
        t.s.editor.comment_syntax(b),
        Some(CommentSyntax::line("--"))
    );
    assert_eq!(described(&t.s, "C-c C-l").as_deref(), Some("lamd-check"));
    assert_eq!(described(&t.s, "C-c C-c").as_deref(), Some("lamd-generate"));
    // Not in another buffer.
    let notes = t.p.join("notes.txt");
    t.open(notes, "text-mode");
    assert_ne!(described(&t.s, "C-c C-l").as_deref(), Some("lamd-check"));
}

/// Declared lazily with `#:mode`, the package loads at the first `.lamd` file, whose buffer
/// is in `lamd-ts-mode` until then and in `lamd-mode` after (edom's SYN-0011).
#[test]
fn a_lazy_declaration_loads_the_package_at_the_first_lamd_file() {
    let mut t = Lamd::lazy("lazy");
    let b = t.open(t.sample(), "lamd-mode");
    assert!(!t.s.editor.is_lazy_stub("lamd-mode"));
    assert!(!t.s.editor.is_lazy_stub("lamd-check"));
    assert_eq!(t.s.editor.buffer_language(b), Some(Language::Lamd));
    assert_eq!(described(&t.s, "C-c C-l").as_deref(), Some("lamd-check"));
}

#[test]
fn lamd_check_runs_just_check_on_the_file_from_its_directory() {
    let mut t = Lamd::new("check");
    let file = t.sample();
    t.open(&file, "lamd-mode");
    assert_eq!(t.keys("C-c C-l"), None);
    t.until_message("just check Section2.lamd: done");
    let runs = t.processes.spawned();
    let run = runs.iter().find(|c| c.program == "just").expect("just ran");
    // By name, from the file's directory: the recipe joins FILE to that directory.
    assert_eq!(run.args, ["check", "Section2.lamd"]);
    assert_eq!(run.dir.as_deref(), file.parent());
    assert!(t.s.editor.find_buffer(OUTPUT_BUFFER).is_some());
}

#[test]
fn lamd_generate_runs_just_lamd() {
    let mut t = Lamd::new("generate");
    t.open(t.sample(), "lamd-mode");
    assert_eq!(t.keys("C-c C-c"), None);
    t.until_message("just lamd: done");
    let runs = t.processes.spawned();
    assert!(runs
        .iter()
        .any(|c| c.program == "just" && c.args == ["lamd"]));
}

#[test]
fn an_unsaved_buffer_is_not_checked() {
    let mut t = Lamd::new("unsaved");
    t.open(t.sample(), "lamd-mode");
    t.s.editor.set_evil(false);
    edom_integration::type_text(&mut t.s, "x");
    t.settle();
    let error = t.keys("C-c C-l").expect("refused");
    assert!(error.contains("Save Section2.lamd first"), "{error}");
    assert!(t.processes.spawned().iter().all(|c| c.program != "just"));
}
