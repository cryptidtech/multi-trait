# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [2.0.2] - 2026-12-30

### Security

- CI toolchains. The MSRV job installs toolchain 1.99.1 through the
  `toolchain` input of the action snapshot and runs `cargo +1.99.1
  check` explicitly (security audit finding X4)
- License gate. The audit workflow runs `cargo deny check advisories
  bans licenses sources` (security audit finding XC-16)
- Lint hardening. The manifest lints forbid `unsafe` code, and
  SECURITY.md names the forbid policy (security audit finding XC-15)
- Fuzz coverage. A weekly scheduled workflow lints and smokes the eight
  decode targets in `fuzz/fuzz_targets/` on the macOS self-hosted
  runner (security audit finding XC-12)
- Policy text. SECURITY.md documents the CI trust model and adds the
  supported-version table (security audit findings XC-11, XC-13)

## [2.0.1] - 2026-12-27

### Changed

- Updated the `criterion` dev-dependency from 0.5 to 0.8 (PR #10, merge 31c21ff).

## [2.0.0] - 2026-12-24

### Changed (breaking)

- Strict boolean decoding (security audit finding MT-01). `bool`
  decodes from the varint 0 (false) and 1 (true) only. Any other varint
  value returns a structured error. Values such as 42 decoded as `true`
  before; they now fail to decode.
- Varint wire length caps (security audit finding XC-03). `u64`,
  `usize`, and every smaller unsigned type decode from at most 9 octets
  (63 value bits). The varuint specification says: "Implementations MUST
  restrict varuints to a maximum of 9 bytes (63 bits) to prevent
  denial-of-service attacks involving arbitrarily large encoded
  integers". The minimal 10-octet encoding of `u64::MAX` (values from
  2^63 up) has no wire form and fails to decode.
- `u128` wire rule (security audit finding MT-02). `u128` decodes from
  at most 19 octets, and the terminal octet of a 19-octet encoding may
  carry at most 2 value bits. A bigger terminal payload returned a
  truncated value before (two encodings mapped to one value); the
  decoder now rejects it. `u128::MAX` still round-trips through its
  minimal 19-octet encoding.
- The accepted decode set shrank, so this release is a major bump.
  The traits of this crate sit in the public API of every family crate;
  family crates take their own major bumps.

### Added

- Three public `Error` variants: `InvalidBool`, `VarintTooLong`, and
  `VarintTerminalTruncation`. Each names the violated wire rule and
  carries its structured fields.
- Fuzz targets for every `TryDecodeFrom` form: `fuzz_bool`, `fuzz_u8`,
  `fuzz_u16`, `fuzz_u32`, `fuzz_u64`, `fuzz_u128`, `fuzz_usize`, and
  `fuzz_flexbytes` in `fuzz/`.
- A scheduled audit workflow (`.github/workflows/audit.yml`): weekly
  `cargo audit` and `cargo deny check advisories bans sources` with a
  committed `deny.toml`.

### Security

- Lock updates: moved `serde_json` to 1.0.157, past the dev-only
  advisories RUSTSEC-2026-0649, RUSTSEC-2026-0650, and
  RUSTSEC-2026-0659 (via the criterion dev-dependency chain); cleared
  the yanked `pin-project-lite` 0.2.18 and `serde`/`serde_core`/
  `serde_derive` 1.0.229 pins. `cargo audit` now reports zero
  vulnerabilities and zero warnings.
- CI: every self-hosted job refuses fork pull requests. A
  `permissions: contents: read` block covers all jobs. Every `uses:`
  action is pinned to a full commit SHA. The audit install command pins
  `cargo-audit` 0.23.0 and `cargo-deny` 0.22.3 with `--locked`.
- CI: a fuzz job compiles every fuzz target with a committed fuzz
  lock file.
- `SECURITY.md`: reports go through the private GitHub Security
  Advisory channel; the wire caps and the supported version 2.0.0 are
  documented.

### CI

- Added a macOS build job covering aarch64-apple-darwin and x86_64-apple-darwin on the self-hosted macOS runner pool.

## [1.1.0] - 2026-10-08

### Changed
- Raised `rust-version` from 1.85 to 1.99 in `Cargo.toml`. The CI MSRV
  job now installs Rust 1.99.0. The README MSRV line reads 1.99. A minor
  release carries this change. A raised MSRV is possibly breaking under
  the Cargo book rules.
- Made `EncodedBytes::len` and `EncodedBytes::is_empty` const. This
  change is additive. Fixed the clippy 0.1.99 `assert_is_empty` findings
  in the unit tests and the basic example. No public item was removed or
  renamed.

## [1.0.5] - 2026-07-29

### Changed
- Rewrote `README.md`, `SECURITY.md`, and `CHANGELOG.md` in ASD-STE100
  strict mode. Removed marketing language, passive voice, and long
  sentences.
- Fixed `README.md` inaccuracies. The "Supported Types" section now lists
  the `[u8; N]` impls for `EncodeInto` and `TryDecodeFrom`. The "Error
  Types" section now lists `InsufficientData` and `InvalidEncoding`. The
  test count now reads 155.
- Fixed `SECURITY.md` inaccuracies. The "Bounded Operations" table now
  notes that `EncodeInto` for `[u8; N]` is unbounded. The "Version
  History" section now shows 1.0.5 as the current version. The
  best-practices examples no longer reference nonexistent error variants.
- Updated `README.md` install version from `1.0` to `1.1`.

## [1.0.4] - 2026-07-16

### Security
- Removed the unmaintained `serde_cbor` dev-dependency. This addresses
  RUSTSEC-2021-0127.

### Changed
- Removed the redundant `unsafe impl Send/Sync for EncodedBytes`. The
  type gets `Send` and `Sync` from its `Vec<u8>` field. The crate
  `#![deny(unsafe_code)]` policy now holds without exception.
- Updated `SECURITY.md` to state the zero-unsafe claim correctly.

## [1.0.3] - 2026-07-15

### Added

- `#[inline]` on hot encode and decode paths. This covers `EncodeInto`
  impls for all integer types and `bool`. It covers `TryDecodeFrom`
  impls for all integer types, `bool`, and fixed-length arrays.
- MSRV declared as `rust-version = "1.85"` in `Cargo.toml`. CI verifies
  the MSRV with a dedicated job.
- `cargo audit` job in CI.
- `cargo fmt --check` and `clippy -D warnings` steps in CI.
- `no_std` build verification job in CI.
- Clippy lint configuration. `[lints.clippy]` sets `pedantic`, `nursery`,
  and `cargo` groups to `warn`. `[lints.rust]` sets `unsafe_code` to
  `deny`.
- Length-bounds documentation on the `TryDecodeFrom` trait. The doc notes
  that integer decoders rely on `unsigned-varint` byte limits. It advises
  callers that decode length-prefixed payloads to set their own upper
  bound.

### Changed

- Edition updated to 2024 from 2021.
- Clippy pedantic, nursery, and cargo warnings resolved across all
  source, examples, and benchmarks.

## [1.0.0] - 2026-07-13

### Changed
- Synced from the bettersign workspace (`bs-multitrait` 0.7.0).
- Renamed the crate from `bs-multitrait` to `multi-trait`.
- Initial published release on crates.io as `multi-trait`.

## [1.0.1] - 2024-08-27

### Fixed
- Fixed the `no_std` build. Added `alloc` imports to all modules.
- Fixed error handling in `no_std` mode. The `UnsignedVarintDecode`
  error variant is now conditionally compiled.
- Removed unused imports found by clippy.

### Changed
- Improved code quality with clippy pedantic lints.
- Added numeric literal separators for readability.
- Changed `assert_eq!(val, true)` to `assert!(val)` for idiomatic code.
- Changed indexing loops to iterators where applicable.

### Documentation
- Improved documentation formatting.
- Added error handling examples.
- Improved module-level documentation across all traits.

## [bs-multitrait 1.0.0] - 2024-04-14

### Added
- Initial stable release as `bs-multitrait`.
- Core encoding traits: `EncodeInto`, `EncodeIntoBuffer`,
  `EncodeIntoArray`.
- Core decoding trait: `TryDecodeFrom`.
- Null value traits: `Null` and `TryNull`.
- Validated newtype: `EncodedBytes` for type-safe varint-encoded byte
  sequences.
- Error handling with the `Error` enum.
- Full `no_std` support with `alloc`.
- Thread-safe implementations (`Send + Sync`).
- Test suite with 105 tests: unit, property-based, security,
  concurrency, and round-trip tests.

### Performance
- Zero-copy decoding with slice references.
- Zero-allocation buffer encoding.
- Stack-only encoding for embedded systems.
- Single-allocation encoding for heap operations.

### Documentation
- Module and trait documentation.
- Usage examples for all public APIs.
- Performance characteristics documentation.
- Thread safety documentation.

[1.1.0]: https://github.com/cryptidtech/multi-trait/compare/v1.0.5...v1.1.0
[1.0.5]: https://github.com/cryptidtech/multi-trait/compare/v1.0.4...v1.0.5
[1.0.4]: https://github.com/cryptidtech/multi-trait/compare/v1.0.3...v1.0.4
[1.0.3]: https://github.com/cryptidtech/multi-trait/compare/v1.0.1...v1.0.3
[1.0.0]: https://github.com/cryptidtech/multi-trait/releases/tag/v1.0.0
[1.0.1]: https://github.com/cryptidtech/multi-trait/compare/v1.0.0...v1.0.1
[bs-multitrait 1.0.0]: https://github.com/cryptidtech/multi-trait/releases/tag/bs-multitrait-v1.0.0