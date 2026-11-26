# Explicit public food collection

`government::food_stores::delivery` provides explicit receiving decisions against
finite municipal food and an actual approved allowance. Political approval,
addressed knowledge, private contributions and physical collection remain
separate contracts. This is a Rust API; automatic civic participation and new CLI
activation selectors are not implemented by this component. Teros card #513 remains
the task source.

## Prepare and collect

`prepare(world, grant, quantity)` reconstructs the current effective approval,
its named beneficiary, and that person's knowledge. Only their own actual closing
ballot or an original addressed hearing supplies knowledge. A bystander or another
household member does not inherit it. Approval supplies no food or private-store
access by itself.

Preparation observes living named rosters, physical presence, receiver accounts,
current public stock, remaining allowance, shared capacity and available work.
The recipient independently chooses accept/decline using saved
`public_food_accept` and `public_food_decline` weights. Missing weights are zero;
missing preferences imply no consent. The saved choice retains seed, counter and
draw. Cold replay additionally binds that seed to the actual world's seed,
refusing a self-consistent rewrite of both decision and receipt.

`receive(world, intent)` repeats preparation and refuses stale terms before any
work is spent. A real pending day before monthly-ledger closing is required.
Accepting and declining both spend actual recipient labor/action capacity and one
decision counter. A different actual paid action cannot share that work claim.
Unexpected failures after mutation poison execution rather than allowing a retry
against a partially applied transfer.

Only acceptance debits public food and increases cumulative public release. The
same finite quantity credits the receiver. Cumulative per-grant usage is bounded
by the original allowance; partial collection never renews its full cap. Declining
moves no food and spends none of the cap. Later collection still requires an
unexpired, unrevoked, effective original permission. The coin treasury and private
donor reserves are not outgoing accounts for this operation.

## Receiving and storage

A settled receipt credits the receiving site's `food_reserve` and `ledger_received`.
Its actual physical roster must match population. An already-open current
accounting period can receive before today's ordinary meal. A previously closed
old period refuses until ordinary period opening; a partial meal need not become
a full meal before receiving.

A searching/camped frontier household receives into its existing finite lifetime
food account, with checked living membership, location, travel, fatigue and labor
arithmetic. Its existing food equation must reconcile. Receiving is not a way to
hide unexplained old food. Traveling or unavailable workers refuse.

The public received marker is a lifetime subset of existing incoming food, not a
second supply or a new nutrition effect. Neither form grants immediate hunger,
consumption or reproductive support. Later ordinary source meals consume actual
food and supply those effects. The received subset survives monthly closing.

Collection requires the versioned shared-storage contract described in
[municipal food stores](MunicipalFoodStores.md). Previously funded legacy saves
need an explicit completed-day storage upgrade; preparation does not migrate them.
All public accounts at the receiving settlement occupy the same supported
capacity. Collection within the source store nets released public holdings against
private intake. Other receiving stores need actual space. Current physical
encounters use the existing coarse macro-chunk locality; this is not a courier or
long-distance cargo model.

## History and ownership

The first paid receiving choice declares `municipal_food_delivery_v1` under the
strict public-food history header. Receipts bind actual original approval and
knowledge, named actor/group, source decision, before/after accounts and cumulative
usage. Replay derives public pools, grant usage and received subsets from durable
history; no input-declared valid/active map grants authority.

Original approval is checked at the historical receipt boundary. Later revocation,
expiry, changes of office or movement may block a new collection without erasing
a valid past debit. A manually balanced pair without an actual receipt cannot
reconcile the public account. Unknown contracts and older readers must refuse the
extension.

Serialize, clone and reload the complete `NativeDocument`. Its borrowed execution
Value omits older census rows and is not a complete export.

## Validation scope and remaining work

The isolated seed-bound component profile passes 30 cases, 0 failed/ignored/measured,
487 other library cases filtered, in 152.23s test execution. It includes genuine
approval/notice/acceptance, independent decline, finite cap across actual days,
real work contention, stale inputs, repacked seed-source tampering, account/model
forgery, actual later revocation/expiry and optional function/caller profiling
without saved-state changes. Earlier funding, storage and receiver-account cases
are included, not additional independent cases.

Complete ordinary/native/partial continuation reaches completed day 71. A separate
ordinary execution preserves the received subset through actual monthly close at
completed day 100. The prior optimized shared-storage reader accepts the original
pre-delivery snapshot and refuses delivered snapshots. These civic snapshots are
source wrappers without a standalone CLI export envelope. Original annual
controls and matched phase/RSS acceptance remain separate requirements.

The actual profile is `cargo test --locked --lib government::food_stores -j1 --
--test-threads=1` with test/dev debug information and incremental compilation
disabled. The canonical locked all-target/no-fail-fast gate passes 966 cases across all
95 targets (93 nonempty), with zero failures, ignored, measured or filtered cases.
It verifies all 292 source inputs, including the five examples absent from the
isolated draft. Test execution totals 3610.55 seconds; command wall time is
1:06:17. The isolated normal release build passed in 596.37 seconds. These builds
and checks overlapped other validation; they are not matched performance comparisons.
All three original 90-day natural controls retain byte-identical complete exports
and unchanged requests/responses, work and reload counts. Original 1401-resident
annual trials are running separately against this pinned source, retaining their
original rules and horizons; no completed annual or new-policy acceptance is
claimed from starting them. The older shared-storage gate of 951 cases across 95 targets accepts its
parent commit 12e02d6 and does not validate the added delivery code.

Positive complete public-grant delivery scenarios currently exercise settled
receivers. The frontier account primitive uses a real generated settler world;
an actual complete frontier grant/hearing/collection/meal scenario is still
required. The retained civic fixture has two established families and no frontier
recipient. The cooperative day120 world has a distant camp and an exhausted,
traveling local household, plus mixed private ownership in its municipalities.
Preserve those constraints rather than inventing a recipient or using a ruler's
title to take shared private stores. The explicit
[collective contribution API](MunicipalCollectiveFood.md) provides new paid owner
consent and finite funding. Automatic civic dispatch and the complete frontier
handoff remain unfinished. The delivery validation below predates this separate
collective extension and does not establish its acceptance.

Integrated evidence is root-gate-review.json, root-cross-profile-review.json and
matched-normal-release-review.json. The validated runtime has 158 source inputs,
source SHA256 `e6e84126e8b740e7b6588d5e463c0470ac81ddaf066973a82800c66e6e35002c`.
The isolated release binary SHA256 is
`e7f6e2c87317afab2026c881ad5db51c20d4f912c24eb42abb0e36c3358853d7`.
The installed engine remains unchanged.

Evidence and retained failures are under
`build/public-food-delivery-20261125/`: seed-bound-review.json, the selected-profile
logs, actual old-reader results, complete snapshots and recipient-source inspection.
Both debug and normal-release probes load the same retained complete input,
perform an actual one-unit collection and continue through completed day 71.
All three saved checkpoints match byte for byte across profiles, including
ordinary/native execution and a partial-job cold continuation. The first
cross-profile comparison failed because it compared the original in-memory fixture
export with a reloaded document: the existing native reader normalizes sixteen
`1.0` nutrition observations to integer `1`. Rust structural comparison located
those differences; both profiles now undergo the same load. The original inputs,
failed check and diagnostic are retained. This does not weaken the byte equality
requirement for matched inputs. The fourth-day checkpoint also matches the
original fixture bytes. See matched-normal-release-review.json and
cross-profile-first-difference.jsonl.

An initial repacked seed regression reproduces the pre-fix acceptance. A separate
earlier compiler type error and an LLVM no-space failure are retained; neither was
a test pass. The fixed replay matches the current world's seed.
