# Addressed settlement food requests

The optional `contact_scope: "settlement_residents_v1"` request rule adds actual
living adult residents of a local settlement to the existing personal request
chooser. It does not require that a listener privately owns the settlement store.
The public encounter uses the existing same-macro-chunk abstraction, not tile
line of sight, a broadcast, or a courier. Listener age remains the existing
communication threshold of sixteen years; property consent retains its separate
requirements.

Use `--food-request-contacts=settlement_residents_v1` alongside explicit request
activation and `--food-request-days=N`, or alongside the explicit request model
when generating a new world. Omit the option to preserve existing behavior.
Saved rules are immutable. Existing request policies cannot silently upgrade;
a different explicit upgrade contract would be required. Older readers reject
the unknown rule field. The current candidate has not replaced the installed
engine.

Only public identity, household roster, physical location and settlement status
are contact observations. Listener private food, fatigue, labor and dispositions
do not select contacts. A named personal request choice still spends speaker
work after its source meal. Only its selected listener hears it, and the hearing
neither spends listener work nor increments the listener decision counter.

Request withdrawal uses the same immutable contact scope when selecting and
rechecking the original addressed listener. It still spends the requester’s
actual work and cannot withdraw an unrelated resident’s request.

Cold replay requires the new rule in the original policy declaration. Removing
it from both current metadata and the header does not reinterpret existing civic
receipts as legacy messages. Complete native owners must be exported and reloaded.

Public funding, permission, independent response, notice and physical collection
remain separate. This contact rule provides no access to private reserves and
creates no food or immediate nutrition. Automatic public responses and full
policy annual/performance acceptance remain on Teros card 513.
