# Food and trade in the Observatory

Choose **Economy** for a saved day. Choose a settlement in the menu or select a name in the reserve, trade or order table to follow local shortages, incoming shipments and outgoing trade together. Choose **All settlements** to restore the regional totals.

## Food accounts

The totals cover the current 30-day settlement accounting period through the selected day. For example, day 35 includes days 31–35. A settlement founded during this period contributes only its recorded activity. The reserve balance is opening food plus production and receipts, less meals eaten, spoilage and transfers out. Production includes food gathered and delivered locally. Transfers can include expedition supplies, public deposits and other withdrawals. These accounts exclude stocks carried outside settlement reserves.

Cover estimates whole days of food for the current residents assuming no production, withdrawals or spoilage. Fewer than seven days appear in orange. Low cover can precede a shortage. **Missed meals** counts the positive difference between population and meals served at each recorded daily meal. On day 30 and its multiples, those receipts come from retained balance events. If they have rotated out, a dash indicates unavailable data. Totals show how many settlements contributed when coverage is incomplete.

Field harvest and herd products accumulate over the recorded lifetime of each plot or herd. Collected animal products have already entered settlement supplies. Adding them again to the period totals would overstate production.

## Trade network

Each directed connection groups retained caravan trips from a shipping settlement to its buyer. The two directions of a connection are counted separately. Active trips are outbound or returning. Delivery counts only accepted cargo and earned coins show gross sale proceeds. Trip records may survive a closed order or vice versa. Market orders show the remaining funded demand on open bids. Their deliveries can also appear in the shipment table. A road or outstanding bid alone provides no evidence of shipments.

Run `python3 -m unittest discover -s tools/observatory -p test_economy.py` from the repository root after building the release simulator. Tests use generated saves at days 0, 30 and 35 and controlled examples of shortage and trade.
