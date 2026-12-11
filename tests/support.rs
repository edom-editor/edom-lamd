//! What the tests share: an edom with its real Racket runtime and the Lisp package
//! `edom-lamd` declared with `use-package #:load-path`, at once or lazily with `#:mode`,
//! trusted with the owner's typed yes and loaded in a sandboxed runtime of its own, as the
//! owner's init loads it (edom decision 0191); a project on the real file system; and a
//! fake `just`.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub use edom_core::{FakePipeReply, FakePiped, MemProcesses, ProcessCommand, Value};
use edom_integration::{press, repo_root, type_text};
pub use edom_lisp_host::{HostConfig, InvokeOutcome, Session, SessionOutcome};
pub use edom_test_support::TempDir;

/// The package and its principal.
pub const PACKAGE: &str = "edom-lamd";
/// Where `just`'s output goes.
pub const OUTPUT_BUFFER: &str = "*lamd*";

pub const SAMPLE: &str =
    "-- Figure 1\nf : ↑('a' ⊗ 'b' ⊸ ('a' ⊗ 'b') ⊕ 'c')\nf (a , b) = inl (a , b)\n";

/// The package's source: this repository's main file.
pub fn package_source() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("edom-lamd.rkt")
}

/// An edom with the package, and a project `p/` (it has `.git` and a justfile) with
/// `lamd/Chars/Section2.lamd` and `notes.txt`.
pub struct Lamd {
    pub s: Session,
    /// The temporary directory everything is in, removed when the test ends.
    pub dir: TempDir,
    pub p: PathBuf,
    pub processes: Arc<MemProcesses>,
}

/// The owner's init declares the package with `#:demand #t` and `auto-mode-alist`, which
/// every edom with `lamd-ts-mode` takes.
const DEMAND: &str =
    "#:demand #t)\n(add-to-list 'auto-mode-alist '(\"\\\\.lamd\\\\'\" . lamd-mode))";
/// The owner's init declares the package lazily, with `#:mode`: an edom with lazy major
/// modes (its SYN-0011) loads it at the first `.lamd` file.
const LAZY: &str = "#:mode (\"\\\\.lamd\\\\'\" . lamd-mode))";

impl Lamd {
    /// An edom whose init declares the package with `#:demand #t`, trusted and loaded.
    pub fn new(tag: &str) -> Lamd {
        let mut lamd = Lamd::start(tag, DEMAND);
        lamd.until("the package loaded", |s| {
            s.editor.package_enabled(PACKAGE)
                && s.editor.command("lamd-check").is_some()
                && !s.editor.is_lazy_stub("lamd-check")
        });
        lamd
    }

    /// An edom whose init declares the package lazily with `#:mode`, trusted, not loaded:
    /// `lamd-mode` is a stub.
    pub fn lazy(tag: &str) -> Lamd {
        let mut lamd = Lamd::start(tag, LAZY);
        lamd.settle();
        assert!(lamd.s.editor.is_lazy_stub("lamd-mode"));
        // Its exported commands are stubs too (edom's packages R119).
        assert!(lamd.s.editor.is_lazy_stub("lamd-check"));
        lamd
    }

    fn start(tag: &str, how: &str) -> Lamd {
        let dir = TempDir::new(&format!("lamd-{tag}"));
        let p = dir.path().join("p");
        std::fs::create_dir_all(p.join(".git")).unwrap();
        std::fs::create_dir_all(p.join("lamd/Chars")).unwrap();
        std::fs::write(p.join("justfile"), "lamd:\n\ncheck FILE:\n").unwrap();
        std::fs::write(p.join("lamd/Chars/Section2.lamd"), SAMPLE).unwrap();
        std::fs::write(p.join("notes.txt"), "notes\n").unwrap();
        let pkg = dir.path().join("pkg");
        std::fs::create_dir_all(&pkg).unwrap();
        std::fs::copy(package_source(), pkg.join("edom-lamd.rkt")).unwrap();
        let store = dir.path().join("store");
        let init = dir.path().join("init.rkt");
        std::fs::write(
            &init,
            format!(
                "#lang control\n(use-package edom-lamd #:load-path {:?} {how}\n",
                pkg.display()
            ),
        )
        .unwrap();
        let root = repo_root();
        let mut config = HostConfig::new(&root);
        config.invoke_budget = Duration::from_secs(30);
        config.init_files = vec![root.join(edom_lisp_host::DEFAULT_INIT), init];
        // A package of the store runs only in the sandbox (spec/security/principals.md#R70).
        config.sandbox = Some(edom_integration::test_sandbox(
            "lamd",
            &[store.clone(), pkg.clone()],
        ));
        let processes = Arc::new(MemProcesses::new());
        // compilation-start merges the streams through pipes.
        processes.piped_program("just", |_| FakePiped {
            start: b"ok\n".to_vec(),
            ..FakePiped::new(|_| FakePipeReply::default())
        });
        let mut editor = edom_dist::editor();
        editor.set_process_runner(processes.clone());
        editor.set_evil(true);
        editor.set_package_store(Some(store)).unwrap();
        editor.trust_directory(&p, false).unwrap();
        let s = Session::start_lisp(&config)
            .and_then(|starting| starting.finish(editor))
            .expect("the Lisp runtime starts (run inside `nix develop`, after `just build-lisp`)");
        let mut lamd = Lamd {
            s,
            dir,
            p,
            processes,
        };
        lamd.until("the trust question", |s| {
            prompt(s).starts_with("Trust package edom-lamd")
        });
        type_text(&mut lamd.s, "yes");
        press(&mut lamd.s, "RET");
        lamd
    }

    /// The sample file.
    pub fn sample(&self) -> PathBuf {
        self.p.join("lamd/Chars/Section2.lamd")
    }

    /// Pump until `done`, or fail saying what never came, with the echo area and the log.
    pub fn until(&mut self, what: &str, done: impl Fn(&Session) -> bool) {
        let start = Instant::now();
        while !done(&self.s) {
            self.s.send_events();
            self.s.pump();
            assert!(
                start.elapsed() < Duration::from_secs(60),
                "never: {what}\necho area: {:?}\nprompt: {:?}\n{}",
                self.s.editor.message(),
                prompt(&self.s),
                self.s.editor.message_log()
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Pump a little: what is queued is done.
    pub fn settle(&mut self) {
        for _ in 0..20 {
            self.s.send_events();
            self.s.pump();
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Visit `path` and wait for its mode to be `mode`.
    pub fn open(&mut self, path: impl AsRef<Path>, mode: &'static str) -> u64 {
        let b = self.s.editor.open_file(path.as_ref()).unwrap();
        self.s.editor.switch_to_buffer(b).unwrap();
        let start = Instant::now();
        while self.s.editor.major_mode(b) != Some(mode) {
            self.s.send_events();
            self.s.pump();
            assert!(
                start.elapsed() < Duration::from_secs(60),
                "the buffer is in {:?}, not {mode}\n{}",
                self.s.editor.major_mode(b),
                self.s.editor.message_log()
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        b
    }

    /// Press `keys`, and wait for the Lisp they ran; the error it failed with, if it did.
    pub fn keys(&mut self, keys: &str) -> Option<String> {
        let outcome = press(&mut self.s, keys);
        self.settle();
        failure(outcome)
    }

    /// Wait for the echo area to start with `prefix`.
    pub fn until_message(&mut self, prefix: &str) {
        let wanted = prefix.to_owned();
        self.until(&format!("the echo area says {prefix:?}"), move |s| {
            s.editor.message().is_some_and(|m| m.starts_with(&wanted))
        });
    }
}

/// The open prompt's text, if any.
pub fn prompt(s: &Session) -> String {
    s.editor
        .minibuffer()
        .map(|m| m.prompt().to_owned())
        .unwrap_or_default()
}

/// The error a command failed with, if it did.
pub fn failure(outcome: SessionOutcome) -> Option<String> {
    match outcome {
        SessionOutcome::Lisp {
            outcome: InvokeOutcome::Failed(error),
            ..
        } => Some(error.message),
        SessionOutcome::Core(edom_core::KeyOutcome::Failed { error, .. }) => Some(error.message),
        _ => None,
    }
}

/// The command `key` runs in the current buffer, as describe-key says.
pub fn described(s: &Session, key: &str) -> Option<String> {
    s.editor
        .describe_key(&key.parse().unwrap())
        .map(|d| d.command.clone())
}
