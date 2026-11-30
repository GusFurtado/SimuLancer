# Costs

Most decisions trade one cost for another: a third clerk costs wages, a long line costs customers' patience. Rates on the objects turn the results into money, so the comparison comes out in one number.

```yaml
format: simulancer/0.1
name: service-desk-costs
parts: { one: customer, many: customers }
schedules:
  open: { shifts: ["08:00-18:00"], days: [mon, tue, wed, thu, fri], finish_work: true }
resources:
  clerk: { capacity: 3, schedule: open, cost: { per_hour: 25, overtime_per_hour: 37.5 } }
entities:
  customer: {}
sources:
  door: { creates: customer, arrivals_per_hour: { "08:00-18:00": 30 }, schedule: open }
servers:
  desk: { capacity: 4, process_time: "exponential(5 min)", needs: { clerk: 1 }, schedule: open }
queues:
  line: { from: door, to: desk, cost: { per_part_hour: 40 } }   # what an hour of waiting costs
  out: { from: desk, to: exit }
sinks:
  exit: {}
experiment:
  replications: 30
  warmup: "7 d"
  run_length: "28 d"
  seed: 1
outputs:
  throughput_per: week                       # costs per week too
```

## Choices

- **People and machines cost by the hour.** `per_hour` is for each unit of capacity on shift, whether it's busy or not: staff are paid for the shift. `busy_per_hour` adds what only working costs (energy, consumables, wear). `overtime_per_hour` is what an hour after the shift costs, with `finish_work`.
- **Parts cost as they come in and while they wait.** `per_part` on a source is material or a purchase price; `per_order` on a restocking source is what placing an order costs. `per_part_hour` on a queue is holding stock, or a customer's time.
- **Waiting has no price tag on an invoice.** Put a number on it anyway, as an assumption written next to it, and try a second one: if the decision changes between 20 and 60 an hour, that's worth knowing before deciding.
- **One currency.** Rates are plain numbers; use the same currency everywhere, and name it in the key results' labels ("Weekly cost (R$)").
- **What isn't in the model isn't in the total.** Rent, management and the costs that don't change with the decision can stay out: the comparison is what matters.

## In the results

- Each object with a rate reports its *cost*, per `throughput_per`; the model reports *total cost* and *cost per part* (here, per customer served). The report's *What it costs* section shows each object's share.
- With these rates, three clerks cost 3,882 a week and the waiting 5,811: 9,692 in all. With four (`resources.clerk.capacity: 4`, as a [scenario](../scenarios.md)), the clerks cost 1,227 more and the waiting 4,829 less: 6,090 in all, 3,602 less (± 385). The fourth clerk pays for itself, as long as an hour of waiting is worth more than about 10.
- Make the total cost a key result, with lower as better, and **Try every value** on the clerks finds the cheapest staffing. A rate can be a decision too, to show how the answer depends on it.
- `expect: [{ object: model, measure: total cost, at_most: 7000 }]` keeps a budget in the model's tests.
