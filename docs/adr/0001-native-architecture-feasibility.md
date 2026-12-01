# ADR-0001 — Native ARMv7 client architecture feasibility

Date: 2026-12-01
Status: Proposed architecture; GO for native technical foundation and further qualification (P0.7 physical PASS); full product implementation/release remains conditional on remaining gates.

## Context and decision

Target: iPad 2 (Apple A5, 512 MB), iOS 9.3.5. Independent native client, direct service connectivity, no browser, bridge server or dependency on Wazzup. Prefer upstream Oxidezap mobile-core with native UIKit and a narrow C ABI. Reuse portable ZapFast code only after dependency, licensing and API compatibility review. Do not port the desktop stack wholesale.

## Evidence

- P0 run [46702248258](https://github.com/LMhdez/zapfast-legacy/actions/runs/46702248258): Rust 1.100.0 core and std compile as ARMv7; observed LC_VERSION_MIN_IPHONEOS 10.0.0, not iOS 9.
- P0.2 run [46703993938](https://github.com/LMhdez/zapfast-legacy/actions/runs/46703993938): upstream whatsapp-rust 0.8.0 commit c0d5bac823da23e23d0b749de947241fb5e67000, mobile-core, builds without source modifications. No executable/device test.
- P0.3 run [46713914693](https://github.com/LMhdez/zapfast-legacy/actions/runs/46713914693), job 142880627441: upstream static library with synthetic C ABI canary and Tokio runtime compiled; native control linked and signed with iOS 9.3 SDK. Strict diagnostic link of Rust code against legacy SDK failed with _clock_gettime and _fclonefileat unresolved. These are the observed failures for this canary, not an exhaustive audit of the full engine. No device execution.
- Rust 1.100.0 minimum iOS 10: compiler/rustc_target/src/spec/base/apple/mod.rs; modern std time implementation invokes clock_gettime. Rust 1.73.0 library/std/src/sys/unix/time.rs contains historical Apple mach_absolute_time/gettimeofday implementation.
- ZapFast commit 3b1cb3c96c3a10d67c5be6d223284f5dfb307831 pins a different Oxidezap revision (719f29498124acaede51c555c8f1c7a1c423fb3d); source reuse is not yet demonstrated.

## Alternatives
1. Modern Rust legacy platform backport: preferred for investigation; preserves upstream protocol/crypto and avoids large rewrite.
2. Revived Go target + whatsmeow: fallback investigation, not qualified for iOS 9.
3. Full C/C++ rewrite: high protocol and security maintenance cost; not preferred.
4. Desktop/browser bridge: inconsistent with autonomous native requirement.

## Mandatory gates before development

- G1: genuine iOS 9 deployment target at compilation/link; no fabricated binary metadata, undefined-symbol suppression or disabled certificate checks. Restore compatible clock implementation and ordinary file copy path; audit ABI/imports on target.
- G2: signed executable runs on physical A5: crypto known-answer tests, secure randomness, thread/atomic/timer tests and bounded allocations. No production credentials.
- G3: real portable engine plus host adapters exercise synthetic transport, reconnect, encrypted protocol exchange, persistent session state and crash recovery.
- G4: SQLite schema and migration tests, secrets protected by platform-supported storage, bounded queues and media. Check actual dependencies and licenses.
- G5: strict TLS validation, actual direct service pairing/send/receive/reconnect with authorized test account only; recognize unofficial protocol risk. No account resets or modifications to existing client.
- G6: physical UIKit lifecycle, suspension/reconnect, media fixtures, RSS and responsiveness budgets on A5. Background notification parity is not assumed.

Decision remains provisional until device acceptance. Compilation is necessary but not sufficient. No user data, private repo code, device identifiers or secrets included.

## Checkpoint 2026-12-01 — compiler and integrated adapters

- P0.4 [46714491731](https://github.com/LMhdez/zapfast-legacy/actions/runs/46714491731): stage1 compiler bootstrap succeeded; custom target reported IPHONEOS_DEPLOYMENT_TARGET=9.0. Gate regex incorrectly excluded '='; no iOS 9 object generated or inspected in that run. Compiler binaries were not preserved. Revised workflow applies unified clock and copy patches, preserves compiler/source artifacts before target gate, and checks exact output. The first workflow revision had a YAML generation defect; corrected at 62f2d1431166086bccd6b3ef95ac7ba40bb54743.
- P0.6 [46721499140](https://github.com/LMhdez/zapfast-legacy/actions/runs/46721499140): combined original storage, Tokio, HTTP and WebSocket adapters compiled into static library; signed native control exists, but integrated strict link failed on 17 ring assembly symbols. The two original std missing symbols were absent from the linker error. P0.3b had selected a dSYM for import inspection, so it is not executable import evidence.
- ring 0.17.14 build.rs omits Apple ARM32 perlasm mapping; historical releases had ios32. Current arm-xlate.pl retains ios32 generation. Diagnostic patch at 3c52b232914b15f7ea7baf0016dfd65eb5a51e5a restores mapping and generates assembly from same-version crate sources using a local Cargo override. Checks unchanged lock package graph except ring source/checksum. No disabled TLS checks, no obsolete cryptographic crate substitution. Requires successful build, known-answer crypto tests and certificate rejection tests on A5 before adoption.
- Keep native adapters preferred; a native platform TLS adapter is fallback only if ring cannot qualify. No device or account interaction yet. GO for feasibility work; NO-GO for product implementation until mandatory gates pass.

## Checkpoint 2026-12-01 — ring platform guard and automatic device gate

- P0.6 run [46728110008](https://github.com/LMhdez/zapfast-legacy/actions/runs/46728110008): exact lock-preserving local ring override and combined Rust static library compiled. Link still failed with the same 17 assembly symbols.
- Root-cause candidate confirmed by published ring 0.17.14 source: include/ring-core/target.h explicitly defines OPENSSL_ASM_INCOMPATIBLE for OPENSSL_APPLE + OPENSSL_ARM, which implies OPENSSL_NO_ASM. Restoring only build.rs ios32 selection is insufficient. See https://docs.rs/crate/ring/0.17.14/source/include/ring-core/target.h and https://docs.rs/crate/ring/0.17.14/source/crypto/perlasm/arm-xlate.pl.
- P0.6 revision 60754ec45a1b50c865302655e8c13cc6956ec81a, run [46729788657](https://github.com/LMhdez/zapfast-legacy/actions/runs/46729788657): narrowly restore platform selection and check all 17 exact Mach-O definitions before strict linking. No change to primitive implementation or TLS verification; actual ABI, Apple reserved-register constraints, known-answer crypto tests and certificate rejection on physical hardware still required. Do not ship this fork on compilation evidence alone.
- P0.7 run 46728733895 was green solely because the prerequisite gate completed; the device build job was skipped. It is not a successful device candidate. P0.7 now pins the exact revised P0.6 run and P0.4 run 46725666331, reuses the saved compiler, and checks minimum Mach-O version before publishing any candidate. No executable has been deployed.
- GO only for feasibility; NO-GO for full application development today. If ring cannot pass ABI and cryptographic qualification, investigate the existing transport abstraction with a platform-compatible TLS implementation; do not lower security or introduce a bridge merely to pass compilation.

## Checkpoint 2026-12-01 — successful integrated diagnostic linkage

- P0.6 run [46733194249](https://github.com/LMhdez/zapfast-legacy/actions/runs/46733194249), job 142949868337, commit e034274489de7f006b3f897b37fbb11ea87357a8: all steps passed, including 15 restored assembly definitions, same-release portable Poly1305, signed ARMv7 MH_EXECUTE and audited imports. The two original incompatible std symbols were absent; mach_absolute_time, gettimeofday and fcopyfile were present. Bundled SQLite and all selected adapters linked. This is diagnostic linkage using iOS 10 compiler objects, not a deployable integrated iOS 9 candidate or runtime crypto proof.
- P0.7 run 46733775089 skipped the actual build because P0.4 was still in progress. Do not equate its green gate with a candidate.
- P0.6 native control alone uses iOS 9.0 Objective-C toolchain and is eligible for isolated physical smoke test after byte/metadata verification. Artifact 15534752667 SHA256 5ba0cedeaeb34333372a0f7a31992481ec0e9d285805c93b142513f3665a8cf3. scripts/device-canary.py introduced at 8468b5ced24bc0adc8b89e5a597bbfe00993f5af: requires successful real build job, checks archive digest, executable metadata and transferred bytes, runs as mobile in unique temporary directory; integrated mode additionally requires genuine P0.7 candidate and executable hash. No physical execution observed yet.
- P0.4 still in progress when checked. GO for native technical qualification; product implementation not approved pending physical acceptance.

## Checkpoint 2026-12-01 — genuine iOS 9 code generation

- P0.4 [46725666331](https://github.com/LMhdez/zapfast-legacy/actions/runs/46725666331) succeeded at 20:12:39 UTC. Job 142922812605 generated and inspected an ARMv7 Mach-O object with minimum iOS 9.0, rebuilt std and published compiler artifact 15535556116. This establishes target code generation, not execution on A5.
- P0.7 [46735110643](https://github.com/LMhdez/zapfast-legacy/actions/runs/46735110643) prerequisite gate passed and the real build job 142956848128 started; compiler restoration and target derivation passed. Integrated iOS 9 linkage and physical execution remain separate gates.
- Physical smoke-test runner revision efeacf652578d89c081116a766922dc88a56baab accepts binary or XML SystemVersion.plist. Runner source has not yet been executed on the device.

## Checkpoint 2026-12-01 — physical native control

- User-reported physical test of the pinned P0.6 native control: verified artifact 15534752667, executable SHA256 8fa3256dc45ed483e6dfcafcaef6e333ea09855b28b69b87d20a4665bc4bbc32, 51984 bytes. Executed as mobile on the intended iPad 2/iOS 9.3.5, exit 0. SQLite 3.8.10.2 in-memory CREATE/INSERT, SecRandomCopyBytes, UIKit UITableView class lookup and AVFoundation AVPlayer class lookup passed. This does not demonstrate UI rendering, playback or engine execution. The initial getcwd permission warning was nonfatal. Runner revision bfbfcacb6a1cd1d61fbb1a7fdac37acd691d0683 sets an accessible working directory before dropping privileges. No app installation or real account interaction.
- P0.7 run 46735110643 failed because restored Linux host sysroot lacked proc_macro. Run 46736369911 rebuilt the host sysroot including proc_macro, then failed the directory-layout assertion before the procedural macro smoke test. Revision 9fad002de0964b83dc2aca48b3ec049aabcd718a obtains actual artifact paths from Cargo compiler-artifact messages, validates a coherent host sysroot and requires procedural macro execution. No new iOS incompatibility demonstrated by these failures. Integrated runtime gate remains open.

## Checkpoint 2026-12-01 — genuine integrated iOS 9 candidate

- P0.7 [46737307595](https://github.com/LMhdez/zapfast-legacy/actions/runs/46737307595), job 142964622274, revision a24b2c23c7de6424a3c2373d8157decb436c096c, passed all steps. Host procedural macro executed; actual selected Oxidezap and adapters built with patched Rust; 15 restored ring symbols and portable Poly1305 verified by static checks; signed ARMv7 MH_EXECUTE linked against iOS 9.3 SDK with LC_VERSION_MIN_IPHONEOS 9.0. No newer-target warning matched. Artifact 15536279265, SHA256 f36480dee5f6eb30c7ba8b3b2b8d61aa03e94446a752beb975b88c3f2be3a965, 19101100 bytes, not expired when checked.
- Runner revision e3b9fdc553993ec3afcd76c929589f0ad947027a pins the exact successful run, commit, artifact ID and digest. Physical candidate test exercises RFC5869 HKDF, curve-key generation, Tokio timer/blocking, local TCP, ordinary file copy, bundled SQLite and synthetic client construction. No real service connection, certificate validation handshake, Signal session, app lifecycle or memory benchmark is exercised. No device result yet.
- GO for physical integrated qualification; full application development remains conditional on runtime and security gates.

## Checkpoint 2026-12-01 — integrated physical test timeout

- User-reported physical run of the qualified P0.7 candidate (CI 46737307595, artifact 15536279265): executable SHA256 59ed2928c87c988893aadaffe8f8590c2a725344e3fb45f0321b3697245a8eef, 94917536 bytes. Archive, Mach-O and device byte verification passed. SSH command executing as mobile did not complete within the 120-second local timeout. No program output was observed after the runner's execution notice; stdout buffering may hide progress. Remote process termination is not confirmed, and unique diagnostic files were deliberately retained.
- Physical integrated acceptance FAILED TO COMPLETE, not a demonstrated engine crash or proof of incompatibility. No runtime stage, RSS, CPU, stack or crash report has yet been obtained; executable file size must not be interpreted as measured RSS. Avoid retrying while the previous process may remain active. Inspect process table, scratch files, memory and crash reports before cleanup or a repeat test.
- Diagnostic revision 0e0c4558151fbf348fc2d4dfedf78635a6b431d4 adds six flushed native stderr checkpoints and eighteen Rust stderr checkpoints, covering initialization, entropy, HKDF, Tokio, local TCP, file copy, SQLite, persistence, TLS configuration, HTTP, client construction and shutdown. It keeps the same dev profile and test operations to localize the failure. No new runtime result yet. Later optimized build is a separate experiment, not evidence that the present timeout is caused by lack of optimization.
- Native physical control still PASS. Integrated runtime gate remains open. Architecture is not approved for full product development.

## Checkpoint 2026-12-01 — live integrated process and narrowed runtime stall

- User diagnostic: PID 2593 (mobile), state S, CPU 0.0%, RSS 10220 KiB (9.98 MiB), elapsed 8m54s. Parent SSH shell processes remain. This is a point-in-time RSS, not peak memory or final app consumption. No probe crash report in the supplied listings. The system was not rebooted.
- Scratch files source, copy, synthetic.sqlite, synthetic.sqlite-shm and synthetic.sqlite-wal exist. Based on exact canary sequence, physical HKDF known answer, curve key generation, Tokio timer and blocking task, loopback TCP and file copy passed; SQLite initialization reached, not proven returned. Remaining possible stall points include pool/migrations, persistence, TLS/client creation and runtime shutdown. Preserve PID evidence and synthetic files before retrying; no unrelated process termination.
- Instrumented P0.7 [46741186135](https://github.com/LMhdez/zapfast-legacy/actions/runs/46741186135) passed real build job 142978596881. Artifact 15537308208, digest 94d7062c6f8b5b900ffde87d41069a39e8de016fbb66e3cefb2a8bafd51c583b. Runner pin revision 2bdc4d4352bdb7a515c2dd864885e6a2e449a0b1. Do not execute while original probe remains active. Integrated acceptance remains open.

## Checkpoint 2026-12-01 — physical thread stack diagnosis

- User-provided symbolicated spindump at 20:56:05 UTC: PID 2593, iPad2,4 iOS 9.3.5, 30 samples over 3.03s. Main thread is inside the second Tokio current-thread Runtime::block_on, parked in mio::Selector::select -> kevent; dispatch manager is in kevent_qos; two scheduled-thread-pool workers are waiting via parking_lot and pthread_cond_timedwait_relative_np -> __psynch_cvwait. No SQLite query frame is active in the samples. This is not sufficient to distinguish a lost wakeup, a pending future, or a scheduler/clock issue.
- Synthetic database grew to 245760 bytes; SHM 32768 bytes, WAL 0 bytes. This is not proof of completed migrations. Upstream pool.rs at c0d5bac823da23e23d0b749de947241fb5e67000 uses two shared scheduled-thread-pool workers and Tokio spawn_blocking for native storage. Exact locked Tokio 1.54.1, mio 1.2.3, r2d2 0.8.10, scheduled-thread-pool 0.2.8. No dependency change authorized by current evidence.
- Next discriminating test: verify PID identity, terminate only original diagnostic process, retain original stack and scratch data, execute pinned instrumented P0.7 candidate 46741186135 via runner revision 2bdc4d4352bdb7a515c2dd864885e6a2e449a0b1. Last emitted checkpoint localizes pending operation. Do not infer successful runtime integration from static linkage.

## Checkpoint 2026-12-01 — storage open isolated on physical hardware

- Instrumented candidate 46741186135, artifact 15537308208, executable SHA256 125e45982031dd71750b2e46364af71ad83e722bbd637d8d0838046f03dff9fc, 94951680 bytes. User-reported physical execution confirmed native bundled SQLite 3.54.1 CREATE/INSERT, HKDF, key generation, Tokio timer/blocking, TCP and filesystem canaries. Last checkpoint P07 08 before SqliteStore::open; P07 09 never appeared before 120s local timeout. New temporary directory retained. Remote termination not confirmed. Client construction not reached.
- Exact upstream sqlite_store.rs and database.rs at c0d5bac823da23e23d0b749de947241fb5e67000 confirm default pool_size=1, read_pool_size=1, migrations in first blocking task, then optional reader pool in second blocking task. Revision b81ad2d6970c3f08bbaf9739d03265dc813ffb48 tests public SqliteDatabaseConfig::default().with_read_pool_size(0), preserves writer, migrations, WAL and upstream durability settings, instruments writer dispatch, pool build, checkout, migrations, worker return and async join. This is a proposed diagnostic configuration, not an accepted production decision or proven reader-pool root cause. No dependency change.

## Checkpoint 2026-12-01 — writer migrations complete, async join stalls

- Physical single-connection candidate run 46745928642, artifact 15541310852, executable SHA256 d823cfde10b321e9f7ec29f86564ce66aa0da268a0d2c757c767435b23e81813, 94920928 bytes. S01–S07 emitted, including completed writer pool, WAL, migrations and worker returning. S08 (await completed) never emitted within 120s. Reader pool was not reached. Prior PID 2665 confirmed terminated by user. Latest remote probe termination not confirmed. SQLite initialization work is physically demonstrated; completed join and full storage acceptance are not.
- Exact Mio v1.2.3 source src/sys/unix/mod.rs selects selector waker for iOS by default and supports mio_unsupported_force_waker_pipe; src/sys/unix/selector/kqueue.rs uses EVFILT_USER, EV_ADD|EV_ONESHOT and NOTE_TRIGGER on Darwin. The existing pipe implementation provides a distinct wake mechanism without replacing kqueue I/O. Source: https://github.com/tokio-rs/mio/tree/v1.2.3/src/sys/unix. Lost wake is a hypothesis, not a proven root cause.
- Revision 0646b2e13b1ce9f0f83da3d3897116b8334386ae enables the upstream unsupported diagnostic pipe-waker cfg only for explicit target compilation, captures actual Mio compiler invocation, adds eight delayed cross-thread blocking joins before storage, preserves the single-connection SQLite experiment and all preceding checks. No dependency or security downgrade; the unsupported flag requires physical qualification and a maintainable target-scoped solution before production. Full application development remains conditional.

## Checkpoint 2026-12-01 — integrated physical PASS with pipe waker

- User-reported physical run 46749805406, successful build job 143009542610, head 0646b2e13b1ce9f0f83da3d3897116b8334386ae, artifact 15542662891, archive SHA256 4c88b219bcadd060304da8c9b7de5e8ed55e9657c6218f4c1064bdb387e2cd85, executable SHA256 f55208c2fb866bb3e3f98550e1f0d1b8401bcd82a7909a053be8a3aa3039b304, 94998720 bytes. Runner revision 6c1507f77d351ac0ad53097d8c92edcfdd1a26ec. Executed as mobile; all native, P07 01–18, eight delayed worker completion pairs, and SQL S01–S10 checkpoints passed. Rust returned 0 and device_exit=0. No actual account or service connection.
- The pipe-waker configuration overcomes the previously reproducible writer-join stall in this test. The additional delayed joins change scheduling, so this is not isolated proof of a specific EVFILT_USER kernel defect. Keep kqueue I/O and the single-connection storage configuration as the qualified diagnostic baseline. The Mio flag is explicitly unsupported; a maintained target-specific implementation and repeat/stress testing remain necessary before production.
- Gate reconciliation: G1 passes for the tested candidate; G2 passes core smoke checks only (expanded crypto/ABI, atomic stress and memory bounds pending); G3 partial (actual client construction, loopback and shutdown passed, encrypted exchange/reconnect/crash recovery pending); G4 partial (bundled SQLite 3.54.1 WAL/migrations and persistence manager initialized, durable session/reopen and secret storage pending); G5 pending (TLS connector construction is not a TLS handshake or certificate validation); G6 pending (UIKit/AVFoundation class availability is not app lifecycle/rendering/playback). Prior RSS ~10 MiB was observed in blocked candidates only, not a benchmark of successful candidate or finished app.
- Recommendation: GO for native foundation and continued qualification, retain Rust/Oxidezap/Tokio/UIKit/SQLite, no bridge; no approval claimed for a finished app or full product development before remaining mandatory gates. Next priority is controlled synthetic TLS positive/negative tests and cross-thread wake stress, then persistent state reopen/reconnect and authorized direct service pairing, followed by UI/media/resource qualification. No production credentials, application installation or changes to existing Wazzup required for synthetic tests.
