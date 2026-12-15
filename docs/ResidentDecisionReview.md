# Why different residents should make different choices

**Recommendation. Start with a choice between real jobs and a short memory of what just happened.** Give two neighbors the same opportunities, let them value the consequences differently, and record why. A short temper becomes interesting when a resident can demand restitution, refuse the next order, ask a friend to intervene, or accept a costly compromise.

This is a review of the Rust simulation and a proposed personality model. The economic changes include artisan assignment, household demand and trade. The emotional model below is a design for subsequent work.

## What the code does today

| Decision point | Current behavior | Consequence |
|---|---|---|
| [Settlement decisions](../src/residents/mod.rs), `prepare_decision_with_physical_roster` | Filters by location, age, claims and job constraints. For many jobs it takes the first required workers, then picks the speaker from that smaller list. Daily settlement food has a wider speaker pool. | A one-person job often has a winner before preference enters the calculation. An absent candidate cannot express a preference. |
| [Weights and welfare](../src/residents/politics.rs), `choice` | A resident's category weight competes with waiting. Food pressure can increase work weight by up to 20 and dissatisfaction can raise migration by up to 10. Several civic decisions have extra rules. | A 90 work weight versus 10 wait means 90% acceptance. Adding 20 raises it to 91.7%. Large weight adjustments can produce very little visible variety. |
| [Frontier choices](../src/residents/frontier_day.rs), `choose_indexed` | A seeded speaker sees feasible options. Survival priorities, optional food forecasts and recovery reviews shape the options before a weighted draw. | This path already compares alternatives. Forage and timber share the work preference, and the selected adult may speak for a household with competing priorities. |
| [Industrial work](../src/industry.rs), `commission`, `cycle`, `advance` | An open order favors its proprietor. Other available workers rotate by a stable seeded ranking. A household's feasible product choices reflect broad needs, reputation and monthly variation. | Residents can build expertise, but the artisan accepts a generic workday before picking the exact task. An aggrieved supplier cannot decline one buyer and serve another. |
| [Inheritance](../src/residents/reproduction.rs), `inherit` | A child inherits two alleles per trait, including temperament, with variation and mutation. | I found no direct use of temperament in the two everyday choice paths above. One number cannot distinguish a quick temper from slow recovery after a loss. |
| [Learned values](../src/residents/learned_values.rs), [salience](../src/residents/value_salience.rs), [social learning](../src/residents/social_learning.rs) and [upbringing](../src/residents/upbringing.rs) | Optional systems already represent 19 value axes, their importance, learning from experience, and contact with caregivers and acquaintances. | Craftsmanship, solidarity and kinship can guide everyday tradeoffs. Preserve unknown values as unknown. Reuse the current social contacts and avoid introducing a competing belief system. |

## Checkpoint evidence

I advanced the existing seed 73 living_v3 checkpoint from day 609 to day 784. All nine active settlements delivered at least one commission. Across them the ledgers showed 62 distinct products including raw supplies, 16 deliveries, three failed orders, one repair, two salvaged components, 39 active workshops and 37 coins each in regional import spending and export income. These are simulated shops. There were no corresponding 39 new buildings.

The last **2,048** retained decisions covered part of day 696 through day 784. I grouped records by `reason`, then counted strictly positive entries in each `options` map. This measures the options that survived filtering. It cannot reveal tasks removed earlier.

| Choice presented | Records |
|---|---:|
| One proposed action against waiting | 889 |
| Forage or rest | 762 |
| Rest alone | 377 |
| Rest and one admission-related option | 8 |
| Three or four frontier options | 8 |
| No available adult | 4 |

**Only eight records had three or more positive options.** Introducing an anger modifier alone would change how often a worker says yes, but would rarely let the worker choose a different productive activity.

Of 101 artisan proposals in this window, 85 were accepted by 15 distinct people. Earlier runs from the same save had nine distinct artisans with roster-first selection and 17 after the first assignment revision. Those runs also differed in repairs, specialization or demand scoring, and their retained windows shift slightly. This is a diagnostic comparison from one seed. A controlled test should hold the offers and the other rules fixed.

I found no unpaid delivery in the three affected towns' retained activity. The failed counter also covers expired orders, absent buyers and plans that lose their inputs. The snapshot cannot establish the individual causes. Add a failure receipt with reason and affected parties before allowing an agent to form a grievance. A missed deadline alone is weak evidence of deliberate misconduct.

### What to change first

1. **Offer concrete choices before claiming labor.** Start with a weekly settlement work opportunity. Reuse existing eligibility checks and collect at most four feasible local tasks plus rest. Examples include fixing the household's worn tool, fulfilling a paid order, taking a public repair job, and helping a neighbor. Carry the cost, beneficiary, deadline and known risk on each offer. Preserve emergency food rules and already committed jobs.
2. **Give the worker a voice.** Let eligible residents rank offers. Resolve competition for a shared job using skill, prior commitment and time since the last opportunity. Break ties with a stable draw. Recheck stock, wallets and labor when committing. If someone else took the stock, try the next feasible offer once. Record the difference between unavailability, losing a bid and choosing to rest.
3. **Separate the buyer and the maker.** A household chooses what it needs and what it will pay. A craftsperson decides whether and when to accept it. Reputation should reflect delivery, quality and broken promises separately. A flood, a buyer withholding payment and an unavailable ingredient call for different responses.
4. **Carry commitments across days.** Let residents finish apprenticeships, save for a workshop, support a relative or move away from repeated threats. Start with one active intention, an expiry and a reason to reconsider it. A new opportunity must beat a small commitment bonus to displace the current plan.

## A personality model that fits this simulation

Use four independent kinds of state. Keep all scales bounded and start with integer arithmetic so checkpoints replay deterministically.

| State | Suggested starting representation | Changes when |
|---|---|---|
| Temperament | Anger sensitivity, loss sensitivity, threat sensitivity, reward sensitivity, self-control, sociability, curiosity, empathy, persistence and recovery speed on 0–100 scales | Seed once per person. Allow small developmental changes during upbringing. |
| Feelings | Anger, sadness, fear and joy can coexist. Each has intensity and last update day. | An observed event changes one or more intensities. Feelings decay between events. |
| Relationships and memories | Up to eight salient memories and twelve active ties with trust, gratitude, grievance and last interaction. Preserve existing kinship data separately. | Actions and outcomes change specific ties. Reconciliation can reduce a grievance without deleting the historical event. |
| Values, skills and intentions | Existing learned positions, experience, household needs, one personal goal and a review date | Practice, conversations, success, failure and meaningful changes in circumstances. |

Draw traits from overlapping distributions centered near 50. Reserve extremes for a minority. Give the existing temperament alleles a small influence on general reactivity, leaving the direction of each emotion independent. Let children learn coping behaviors from caregivers and see how adults handle disputes. Avoid assigning traits by race, sex or profession. An angry resident can be highly empathetic and self-controlled.

### Model how the resident interprets an event

Use the existing receipt ID, day, participants and observed outcome. Only witnesses, participants or people who actually hear about the event can respond. Deduplicate the receipt per observer. Ask what was lost, who was responsible, whether the resident had control, and how close they were to those affected.

| Feeling | Likely trigger | Plausible influence | Initial half-life for tuning |
|---|---|---|---|
| Anger | A preventable breach of trust, perceived injustice or repeated disrespect | Demand compensation, seek mediation, favor a different customer, defend a neighbor | 2 days |
| Sadness | Bereavement, loss of a home or failure of a treasured project | Seek company, choose familiar tasks, visit a ruin, commission a memorial | 12 days |
| Fear | A witnessed attack, a dangerous route or a close call | Travel in company, defer a shipment, improve shelter, stock provisions | 4 days |
| Joy | A successful delivery, reunion, harvest or celebration | Teach, share surplus, invest, try a new design | 3 days |

Apply a bounded impulse based on severity, personal relevance and sensitivity. For example, an injustice worth 40 points with full relevance and anger sensitivity 80 could add 52 points using a multiplier of 0.5 + sensitivity / 100. A sensitivity of 20 gives 28. Cap each feeling at 100. After two days at the default half-life the first impulse contributes 26. High self-control changes how anger is expressed. Recovery speed changes how long it lasts. A long-lived grievance can survive a short burst of anger.

Use a fixed-point decay table evaluated when reading an emotion or recording an event. Preserve the last actual event state across reads. Opening Observatory or inspecting a person must never change the next choice.

### One event, three lives

A flood destroys a family workshop. A town official had promised to repair the drainage. Some residents know about that promise, others only saw the flood.

* **Mara** has high anger sensitivity and self-control. She witnessed the promise, demands a public review, and offers to help complete the drain. Her anger subsides quickly. Her distrust of the official lasts until the repair is finished.
* **Iven** is sensitive to loss and values family tradition. The ruined shop belonged to his mother. He salvages her tools, takes familiar work near relatives and later commissions a plaque. The repaired tool can carry the family's history into the artifact system.
* **Sela** has high threat sensitivity and curiosity. She knows only about the flood. She scouts higher ground and saves for a replacement workshop. If others follow, the commercial center of town gradually moves.

The same physical event can change governance, trade routes, building placement and the history of individual objects. Those consequences make personality visible on the generated map.

## How to choose and explain an action

Preserve current feasibility and survival checks. For each remaining option, start with its existing weight and add bounded percentage contributions for expected benefit, personal values, skill, commitments, relationships and current feelings. Multiply by the resulting factor once, clamped initially to 0.25–2.0. Keep forbidden choices at zero. Avoid counting food pressure twice if the survival model already included it.

For example, a repair worth 60 receives +20% for craftsmanship and +15% for a promise, giving 81. A lucrative order worth 90 receives −30% for an unresolved grievance with the buyer, giving 63. Rest stays at 16. The weighted chances are about 51%, 39% and 10%. The resident can still take the paying job when money is short. Use one seeded draw in stable offer order. Separate any new tie-break draws from existing action counters.

Show the top alternatives, their weights, the strongest influences, and the triggering receipt in Observatory. A useful explanation would be “Mara chose the drain repair. She promised the neighbors help and still distrusts the official after the flood.” Generate text from saved evidence. Keep the existing bounded decision history and aggregate older statistics.

## Rollout and acceptance

1. **Observe first.** Count offers per eligible adult, distinct workers per trade, refusals and unavailable actions. Run the proposed scorer in observation mode without consuming a draw or labor. Make personality opt-in at a completed-day boundary. Give old saves neutral moods and no invented memories.
2. **Pilot in one town.** Connect unpaid orders, successful deliveries, repairs and losses to memory and emotion. Test the same offer with anger sensitivity 20 and 80, with blame known and unknown. Verify that restitution helps the relationship and that sadness fades over a longer period.
3. **Connect families and settlements.** Add caregiver influence, apprenticeship, public projects, migration, memorials and artifacts. Preserve the difference between firsthand knowledge and hearsay.
4. **Evaluate paired seeds.** Compare existing logic, offer changes alone, then offers plus personality. Measure how many residents ever had two feasible choices, job concentration among eligible adults, repeat preferences under comparable conditions, reconciliation, household survival, completed orders, settlements lost and trade diversity. Track runtime and save growth per resident. More random switching alone is a poor success criterion.
5. **Guard invariants.** Check equal outcomes after a partial-day reload, no duplicate event responses, no second work claim, conserved coins and inventory, no knowledge of distant unseen events, and unchanged legacy behavior with the feature disabled. Test neutral traits, extreme traits, repeated shocks and a quiet recovery period.

The first milestone is a small town where two equally skilled residents respond differently to a broken agreement, the reason is inspectable, and repairing the relationship changes a later decision.
