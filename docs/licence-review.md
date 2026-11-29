# Licence review

Dependency licences for the chosen stack (Tauri 2 + libcurl), checked 2026-11-29 to inform the
project licence choice (roadmap Phase 0, step 4). Taken from the Tauri prototype, which uses
the same core dependencies the app will start with; repeat with `cargo-deny` in CI once the
real app exists.

## Rust crates (211, normal dependencies on Windows)

| Licence | Crates | Notes |
|---|---|---|
| MIT and/or Apache-2.0 (any combination) | ~170 | Includes Tauri, `curl`, `curl-sys`, `libnghttp2-sys`, `libz-sys`, `webview2-com`, `windows`, serde |
| Unicode-3.0 | 18 | ICU crates (`icu_*`, `zerovec`, `yoke`, ...). Permissive; keep the notice |
| MPL-2.0 | 5 | `cssparser`, `cssparser-macros`, `selectors`, `dtoa-short`, `option-ext` (pulled in by Tauri). File-level copyleft: changes to *those files* stay MPL; using them is fine |
| Unlicense OR MIT | 6 | Permissive |
| BSD-3-Clause (some AND/OR MIT) | 4 | `alloc-no-stdlib`, `brotli`, `brotli-decompressor`, ... Keep the notice |
| Zlib (some OR MIT/Apache) | 4 | Permissive |
| CC0 / 0BSD options | 2 | Public-domain-like |
| Apache-2.0 only | 1 | Compatible with GPL-3.0 and MPL-2.0, **not** with GPL-2.0-only |

## Bundled C libraries (compiled into the exe)

| Library | Licence | Notes |
|---|---|---|
| libcurl 8.22 | curl licence (MIT/X style) | Permissive; keep the notice |
| nghttp2 1.68 | MIT | Permissive |
| zlib | Zlib | Permissive |

TLS uses Windows' built-in Schannel, so no OpenSSL is shipped on Windows. The WebView2 runtime
is not shipped (it is part of Windows; the optional bootstrapper is Microsoft's redistributable).

## Compatibility with the candidate project licences

| Project licence | Compatible with all dependencies? | Effect |
|---|---|---|
| **GPL-3.0-or-later** | Yes. Permissive licences and Apache-2.0 are GPL-3.0-compatible; MPL-2.0 allows combination with GPL (MPL 2.0, section 3.3) | Strong copyleft: anyone distributing FrugiREST or a fork must release the full source under GPL |
| **MPL-2.0** | Yes | File-level copyleft: changes to FrugiREST's files must stay open, but the code can be combined into larger works under other licences |
| GPL-2.0-only | **No** (Apache-2.0 crates) | Ruled out |
| AGPL-3.0 | Yes | Only adds obligations for network-hosted use; FrugiREST is a desktop app. Not needed |

**Decided: GPL-3.0-or-later.** Both candidates worked; GPL-3.0-or-later is the stricter "copyleft" choice (forks stay open
as a whole); MPL-2.0 is friendlier to reuse of parts of the code in other projects. Choice is
recorded in the roadmap Decisions table.

## Obligations either way

- Ship third-party notices (licence texts of all dependencies, including libcurl, nghttp2,
  zlib, Unicode, BSD) in the app, for example an "About / licences" page generated with
  `cargo-about`, and in the installer.
- Add `cargo-deny` to CI with an allow-list of the licences above, so a new dependency with an
  incompatible licence fails the build.
