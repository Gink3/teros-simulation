# Validation candidate source and build chain

Cards510/511/512 on the production Teros board own the parsed-registry,
expected-proposal-JSON and typed-string-array candidates. Their source/build
chain is separately auditable from simulation acceptance. A source audit is
not permission to install a candidate or mark its card Done.

The read-only audit receipt is
`build/validation-source-chain-20261125/verified/result.json`, SHA256
`f81505ba53c4ead119e84ebffa3f03cecff7c5ca8610f0e909ed7064b8ff0df2`.
Auditor source SHA256 is
`400d1b041bdc764498132deba5ca773d4c3702dc22f4dbd5a9806abc44b76d13`.
It completed in1.006s. It reads source files and bounded reports, streams binary
hashes and queries actual executable capabilities; it never parses a world,
runs a simulation, changes a candidate or installs an executable.

| Candidate | Complete source files | Changed paths from preceding manifest | Full gate | Elapsed |
|---|---:|---:|---|---:|
| Parsed registry510 |256|8|772 tests /92 targets|2383.194s|
| Proposal JSON511 |257|6|776 tests /92 targets|2882.922s|
| Typed string arrays512 |258|4|777 tests /92 targets|2661.196s|

Every raw gate log has92 successful target summaries,90 nonempty targets and
zero failed, ignored, measured or filtered cases. Focused checks overlap these
gates and must not be added to their totals. Each complete inventory matches its
source manifest exactly, including build scripts, data, tests and examples.
Reference executable hashes connect each candidate to its predecessor; actual
capabilities match every pinned release build. No new gate was executed here.

The installed baseline is corrected census engine `8bc9d25b`, with255 source
files matching main and the accepted census manifest. The registry candidate
adds one module and changes seven existing paths, including the corrected
profiling test. Proposal and typed candidates add one module each; their other
changes are confined to the audited cofounding source paths. The exact path
sets and full hashes are recorded in the receipt.

All three gated candidates share identical profiling-test bytes at SHA256
`8f295a4a62359aebdf05f28027e86814da90e8273e6d3c273b8fb9a221d00d5d`.
The audit's first two attempts incorrectly expected additional test-file changes
at later edges. Both failures, sources and correction patches are preserved;
the successful audit checks exact inherited bytes instead. No candidate or
reference source was changed to satisfy those checks.

Before adoption, independently verify the complete scoped reviews, original
failed-review preservation, recovered source registries, full native-owner
outputs/checkpoints, current semantic work, refusals, actual partial jobs and
reloads, large-reader probes, allocation evidence and predecessor acceptance.
Recheck the source/build chain against the final integration tree and preserve
the installed executable before replacement. Keep slower/higher-cost results
and distinguish measured allocation reduction from causal overall performance.
Large read-only probes are not a simulated10000-person year. The board remains
the authority for pending work and acceptance status.
