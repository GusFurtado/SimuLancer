# Kanban line

A shop makes steel shafts in two lengths to stock. Customers' orders are filled from the shelves, and kanban cards decide what gets made: a shaft is cut only when a card of its length is free. The card comes back when an order takes the shaft and it's packed.

```
                                                            short_orders
                                                                  ↓
bars_short → saw_short ─┐                   ┌→ short_shelf → pick_short ─┐
                        ├→ lathe → grinder ─┤                            ├→ pack → customers
bars_long  → saw_long  ─┘                   └→ long_shelf  → pick_long  ─┘
                                                                  ↑
                                                             long_orders
```

## How the kanban is modeled

SimuLancer has no kanban object. The model builds the loop from three general tools:

- **The cards are resources the shafts carry.** Each saw `takes` a card as it starts a shaft. The shaft keeps the card on the floor and on the shelf, and `pack` gives it back (`gives_back`). A saw without a free card waits, so the cards cap the shafts of each length on the floor and on the shelf together. See [Resources parts carry](https://www.gustavofurtado.com/SimuLancer/models/#resources-parts-carry).
- **One set of cards per length, each taken at that length's saw.** `takes` belongs to a server, not to a part type. A card taken at the lathe would be the same for both lengths, so each length has its own saw and its own cards. The grinder sends each shaft to its shelf by type (`by_type`).
- **Orders filled from the shelf.** An order is assembled with a shaft of its length (`assembles`), so it waits only while its shelf is empty. `keeps_clock_of` times the shipment from the order, and the order queue's `target_wait` of one minute counts the orders filled from stock.

No new logic is needed: the "signal" that starts a shaft is a card going back to its saw.

## Modeling assumptions

- **Demand:** 6 orders an hour for short shafts and 4 for long ones, at random. Each order is for one shaft, and an order that finds no stock waits for one.
- **Bar stock is always there:** each source keeps a bar ready at its saw, so only the cards decide when a shaft is started.
- **The lathe is the bottleneck,** about 90% busy: 4.8 minutes for a short shaft and 6.3 for a long one on average, with some spread. The saws (3 minutes) and the grinder (4 minutes) have room to spare.
- **Cards:** 10 for short shafts and 7 for long ones. They're the only limit on stock and work in process; the queues and shelves have no capacity of their own.
- **Results** are measured over four weeks after a one-week warm-up, 400 replications: the order lead time has a long tail, from the few times a shelf runs empty.

## What the cards change

- **More cards** hold more stock on the shelves, and fewer orders wait. The work on the floor hardly grows: once there's enough stock, a card waits on the shelf, not in front of the lathe.
- **Fewer cards** keep less stock, and more orders wait for a shaft to be made. With 3 cards for short shafts, about half of their orders find the shelf empty, and the average wait is 21 minutes. With fewer still, the short shafts' cards would barely keep up with demand, so the Simulation page starts at 3.
- **Throughput** doesn't depend on the cards: the line makes what customers take.

With 10 and 7 cards, about 89% of short-shaft orders and 98% of long-shaft orders are filled from stock. Short shafts sell more and run out first: try moving cards from long to short.

## Why not one pool of cards (CONWIP)?

One pool of 17 cards shared by both saws caps the total. It doesn't say which length to make: a free card goes to whichever saw asked first, so the saws take turns. Long shafts, which sell less, end up holding the cards on their shelf, and short-shaft orders are never filled from stock. In this model, that line ships 8 orders an hour instead of 10. CONWIP suits a line that makes to order. With several products made to stock, each product needs cards of its own, as here.

## Data

All times and rates are illustrative.

## Not modeled

- Machine failures and operators.
- Cards moved in batches: each card goes back to its saw as soon as its shaft is packed.
- Changeovers at the lathe between the two lengths.
