# Expected proposal JSON during founding validation

Teros card511 follows435/510. This is an isolated Rust candidate based on510
source runtimeaf0a5c2 (documentation parented7ffe2). It does not alter the frozen
510 source,engines,inputs or comparisons;510 acceptance gates promotion.

The measured remaining static registry path allocates885023200 gross requested
bytes per100 full checks of the original day365105-record book. Source-bound
component observations and limitations are in docs/FrontierRegistryPass.md and
the sibling integration worktree's build/registry-validation-breakdown/. Child
checks overlap and cannot be added into a timing/allocation partition.

`proposal_json::Expected` borrows one immutable typed Proposal and lazily builds
its full serde_json Value. Each receipt comparison still performs full Value
equality. Only the expected representation is shared through Agreement, Registry
opening/ending proofs, camp/supply, construction replay and foundation checks.
Every original validator,day bound,ballot,arithmetic,stock/labor/ownership check
still executes. Public validation entrypoints create fresh contexts; separate
passes such as derived commitment rebuilding keep their own fresh context.

The context holds a real immutable borrow, not a world-address table or supplied
proof. All Proposal fields currently have ordinary immutable borrowed semantics;
a future interior-mutable/custom-serializer field requires reviewing this rule.
Reference identity only chooses expected data for that same borrowed object. A
foreign/equal-valued proposal always serializes its own expected value freshly.
No receipt,validity,permission,current-world result or previous day is cached.
Unknown fields,numeric types,array order and every actual field remain part of
exact full JSON equality. Contexts end with their stack invocation and cannot
survive public calls,jobs,save/reload or user callbacks.

Profiling adds only lazy `cofounding.proposal_json.*` data diagnostics:
comparisons,constructions,reuses and foreign constructions. Disabled profiling
reads no clocks or allocated counter rows. These counters must not be mistaken
for skipped semantic validators. Tests must verify positive reuse and unchanged
original activity; release acceptance must keep every non-diagnostic function,
caller,counter,job,model,decision,complete file/checkpoint and refusal identical.

The first focused run passes10 unique cases (four new exact-data/receipt cases
plus510's six parsed-pass cases,including the actual natural H1/R16/aid whole
ordinary/native/partial month). Execution is189.11s; invocation including fresh
compilation is474.985506s. Original source/log/results remain under
`build/proposal-json-tests/first-source/` and the original focused filenames.

Two over-wide private Agreement helper visibilities were narrowed and an unused
private deposit wrapper removed. The final source's four new cases pass in0.05s
execution (192.87s including compilation),zero failures/ignored; only the
pre-existing leadership unused-mut warning remains. These four overlap the ten,
not additional unique cases. The six older-source cases are rerun by the final
integrated gate before any acceptance claim. Source hashes match the frozen257
file manifest
`eb8fe11baf02cfe45135a5cb3726135d166877af13a491e8c8a396a082980fa8`.
Own complete all-target gate and normal locked prebuild are live against that
source; full release comparisons remain required and are not yet accepted.

Required next checks include exact original-vs-candidate static allocation on
full original day100/day365 books, bounded expected-data retention, full targeted
and integrated gate, normal release and the complete inherited matched scope.
Both full1401-person annual horizons,active month,saved-world publication/reload,
refusals,partial jobs and full10000-person reader inputs remain required. Retain
all setup/validation/simulation/publication/teardown/RSS/slower/default results.
No installation,universal speed/memory claim,rule/horizon changes or pushes.
