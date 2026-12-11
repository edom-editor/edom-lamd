#lang control
;;; edom-lamd.rkt --- LambekD surface syntax (.lamd): its mode, comments and checker
;;
;; `lamd-mode` for LambekD files, from the core's `lamd-ts-mode`, which highlights them.
;; It needs an edom with `lamd-ts-mode` (edom SYN-0010, not on edom's main yet).
;; Comments are `--` to the end of the line.
;; `lamd-check` runs `just check FILE` and `lamd-generate` runs `just lamd`, both from the
;; file's directory, so `just` finds the project's justfile above it, and only where the
;; owner trusts the code. A package cannot set auto-mode-alist (decision 0191): the owner's
;; init says which files are LambekD, after (use-package edom-lamd ... #:demand #t), with
;;   (add-to-list 'auto-mode-alist '("\\.lamd\\'" . lamd-mode))
;; or, on an edom with lazy major modes (SYN-0011), with use-package's
;;   #:mode ("\\.lamd\\'" . lamd-mode)
;; whose stub of lamd-mode an older edom would not let define-derived-mode replace.

(define-package edom-lamd
  #:version "0.1"
  #:description "LambekD surface syntax (.lamd): mode, comments, just check; needs edom's lamd-ts-mode"
  #:powers ((process "just"))
  ;; lamd-mode is not exported: on an edom without SYN-0011 its stub would make its
  ;; define-derived-mode fail ("lamd-mode is a command already"). #:mode stubs it lazily.
  #:exports (#:commands (lamd-check lamd-generate)))

(define-setting check-timeout 600
  "The longest lamd-check or lamd-generate may run, in seconds; it is stopped after that."
  #:type int)

(define output-buffer "*lamd*")

;; From the core's lamd-ts-mode, which colours LambekD with its grammar (edom SYN-0010).
(define-derived-mode lamd-mode lamd-ts-mode "LambekD"
  "LambekD surface syntax (.lamd): C-c C-l checks the file (lamd-check), C-c C-c
regenerates the project's output (lamd-generate)."
  (setq-local comment-syntax "--"))

;; The file of the buffer, saved: what `just' reads is the file on disk.
(define (lamd-file)
  (define file (buffer-file-name))
  (unless file (user-error "This buffer visits no file"))
  (when (buffer-modified-p) (user-error "Save %s first" (file-name-nondirectory file)))
  file)

;; Run `just ARGS' from DIR, where the project's code is (the justfile and what it runs).
(define (run-just dir args)
  (define root (or (project-current nil dir) dir))
  (trusted-or-ask (directory-file-name root) "just would run the project's justfile" "just")
  (compilation-start "just" args
                     #:name output-buffer #:directory dir #:code-from root
                     #:timeout check-timeout
                     #:progress (format "just %s" (string-join args " "))
                     #:on-exit (lambda (end)
                                 (message "just %s: %s" (string-join args " ")
                                          (cond [(plist-get end ':not-found) "just was not found"]
                                                [(plist-get end ':timed-out) "timed out"]
                                                [(plist-get end ':cancelled) "stopped"]
                                                [(equal? (plist-get end ':code) 0) "done"]
                                                [else (format "exit %s" (plist-get end ':code))])))))

(define-command lamd-check #:effect external
  "Regenerate and check the buffer's file: `just check FILE' in its directory."
  (define file (lamd-file))
  ;; By its name: the recipe joins FILE to the directory it was invoked from.
  (run-just (file-name-directory file) (list "check" (file-name-nondirectory file))))

(define-command lamd-generate #:effect external
  "Regenerate the project's LambekD output: `just lamd' in the file's directory."
  (run-just (file-name-directory (lamd-file)) (list "lamd")))

(define-keys lamd-mode-map
  "C-c C-l" lamd-check
  "C-c C-c" lamd-generate)
