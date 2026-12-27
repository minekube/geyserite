# Lints

`tools/check.sh` runs everything that says whether code is right without running it, and CI runs the same script:

| Check | Looks for |
| --- | --- |
| `cargo fmt` | The format in `rustfmt.toml` |
| `cargo shear` | Dependencies that nothing uses, and files that no `mod` names |
| `cargo deny` | Licenses, sources, versions in several copies and packages we don't want, see `deny.toml` |
| `cargo clippy` | The lints in `Cargo.toml` and `clippy.toml`, and the defaults of rustc, clippy and Cargo |

`.github/workflows/advisories.yml` looks for advisories once a week, as they appear without any change here, and in pull
requests that change `Cargo.lock`.

No lint sees a lock that is held in the arguments of a call. `bun run locks` in `tools/port-analyzer` does.

An exception stands where it is needed, as `#[expect(some_lint, reason = "...")]`. It is an error too once it isn't
needed any more. `crates/sctp-proto` and `crates/str0m-rust-crypto` belong to others and stay as they are.
The copied `crates/bedrock/nbtx` has the lints, but not the format.

A pull request with newer packages is red if one of them brings a second version of another package. That isn't a
broken update: somebody decides whether it is worth it, and adds the older version to `skip` in `deny.toml`.

Unused functions are only found if nothing outside of the crate could use them. So modules are private, and `lib.rs`
names what other crates need. `geyserite-api` and the two protocol crates are complete on purpose, as their Java
originals are.

`too_many_arguments` and `module_inception` are off: Java has as many parameters, and classes named like their package.

## What was tried and left out

The numbers are from December 2026, for the whole workspace and without tests, benchmarks and examples.

| Lint | All | No tests | Why not |
| --- | --- | --- | --- |
| `missing_docs` | 7881 | 7871 | A name often says it all. A comment that repeats it has to be kept right as well |
| `as_conversions` | 2912 | 2151 | Protocols convert numbers all the time, `cast_*` below are the same places |
| `as_underscore` | 15 | 8 | Nearly all turn a struct into a trait object, whose long type is known anyway |
| `unused_results` | 2654 | 1668 | Every `insert` returns something. What must not be ignored is marked `must_use` |
| `must_use_candidate`, `return_self_not_must_use` | 2430 | 2426 | An attribute on every getter |
| `doc_markdown` | 2135 | 2087 | Takes names like GeyserMC for code |
| `arithmetic_side_effects` | 1581 | 1258 | Positions, times and angles. Lengths from the network are checked where they are read |
| `str_to_string`, `use_self`, `unused_trait_names`, `unreadable_literal`, `non_ascii_literal`, `needless_pass_by_value`, `cast_lossless` | 5022 | 3284 | Taste |
| `missing_const_for_fn` | 1341 | 1324 | Nobody calls them in a constant |
| `cast_possible_truncation`, `cast_possible_wrap`, `cast_sign_loss`, `cast_precision_loss` | 2251 | 1617 | Java does the same conversions, and most of them are part of the format |
| `unreachable_pub`, `redundant_pub_crate` | 1032 | 854 | They want the opposite of each other, and unused code is found without them |
| `elided_lifetimes_in_paths` | 881 | 874 | Nearly all of it is the context that every entity gets |
| `indexing_slicing` | 734 | 644 | Nearly all were read, those with data from a client or a server closely. All follow a check or a search |
| `missing_debug_implementations` | 620 | 620 | Would make it easy to log what belongs to players, and the program larger |
| `missing_errors_doc`, `missing_panics_doc` | 687 | 685 | The error types say it |
| `clone_on_ref_ptr` | 531 | 269 | Taste |
| `missing_copy_implementations`, `derive_partial_eq_without_eq` | 644 | 644 | Nobody needs them |
| `wildcard_enum_match_arm` | 309 | 268 | Unknown packets, blocks and components are ignored as in Java |
| `integer_division`, `modulo_arithmetic` | 362 | 145 | Chunks, slots and ticks |
| `expect_used`, `panic`, `unreachable`, `unwrap_in_result` | 368 | 233 | They say why it can't happen, or refuse a broken table at the start. `unwrap_used` is on |
| `let_underscore_must_use`, `let_underscore_drop`, `map_err_ignore` | 352 | 287 | `let _ =` is how to ignore something on purpose. Nearly all were read, and meant that way |
| `suboptimal_flops`, `imprecise_flops`, `float_cmp` | 216 | 193 | The results have to be those of Java, bit for bit |
| `tail_expr_drop_order`, `if_let_rescope`, `keyword_idents_2024` | 153 | 97 | Only matter for the change to edition 2024 |
| `significant_drop_tightening` | 122 | 90 | Wants `drop` calls in places where the lock is needed until the end |
| `disallowed_types` for the locks of `std` | 100 | 61 | They are only a danger with `unwrap`, which `unwrap_used` finds |
| `disallowed_methods` for `thread::sleep` | 19 | 3 | Those three have a thread of their own, and tests may wait |
| `disallowed_methods` for `clamp` | 32 | 31 | Only panics if a limit is no constant, which clippy can't tell apart. All limits are fixed now |
| `string_slice` | 87 | 65 | All read: one could cut a character in half, the others follow a search |
| `iter_over_hash_type` | 70 | 56 | On only where packets and NBT are written. For the others the order doesn't matter |
| `option_if_let_else`, `map_unwrap_or`, `needless_for_each`, `single_match_else`, `if_not_else`, `or_fun_call`, `match_same_arms` | 317 | 266 | Taste |
| `too_many_lines`, `struct_excessive_bools`, `similar_names`, `items_after_statements` | 132 | 88 | The Java originals are like that |
| `needless_collect`, `collection_is_never_read`, `infinite_loop`, `maybe_infinite_iter`, `suspicious_operation_groupings` | 25 | 17 | All read: every one was right on purpose, mostly to let go of a lock first |
