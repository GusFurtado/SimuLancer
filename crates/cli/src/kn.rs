//! Selecting the best of several alternatives with Kim and Nelson's
//! fully sequential procedure (KN, 2001), on common random numbers.
//!
//! Every alternative runs `n0` replications first. From those, the variance
//! of each pair's difference sets how far apart two means must be before the
//! worse can be dropped; the gap a pair needs narrows as replications are
//! added. Alternatives still in the running get more replications, the rest
//! none, until one is left or every pair has had all the replications it can
//! need (then the best mean wins). The best is found with probability at
//! least 1 − α whenever it beats the others by at least `delta`, the
//! smallest difference that matters (the indifference zone).
//!
//! Replications are added in stages (here, doubling) rather than one at a
//! time: a pair is only checked at the end of a stage, which drops
//! alternatives later than KN could, never sooner, so the guarantee holds.
//! Each stage reruns every replication from the first, which is cheap next
//! to the doubling and keeps runs reproducible.
//!
//! Kim, S.-H. and Nelson, B. L. (2001), *A fully sequential procedure for
//! indifference-zone selection in simulation*, ACM TOMACS 11(3), 251–273.

/// The outcome of one stage.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    /// The alternatives still in the running, by index, best mean first.
    pub survivors: Vec<usize>,
    /// Replications each survivor needs next; `None` when the selection is
    /// over (one left, or every pair has had all it can need).
    pub next: Option<u32>,
    /// The most replications any pair could need.
    pub most: u32,
}

/// What stays the same through a selection.
#[derive(Debug, Clone, Copy)]
pub struct Setup {
    /// The first stage's replications.
    pub n0: usize,
    /// How many alternatives started.
    pub k0: usize,
    /// 1 when higher is better, −1 when lower is.
    pub sign: f64,
    /// The smallest difference that matters.
    pub delta: f64,
    /// 1 − the probability of finding the best.
    pub alpha: f64,
    /// Most replications to ask for.
    pub limit: u32,
}

/// One stage of KN. `values[i]` is alternative i's result in each
/// replication, all on the same replications (common random numbers), the
/// first `n0` of them the first stage's. `candidates` are the alternatives
/// still in the running.
pub fn step(values: &[Vec<f64>], candidates: &[usize], setup: Setup) -> Result<Step, String> {
    let Setup {
        n0,
        k0,
        sign,
        delta,
        alpha,
        limit,
    } = setup;
    if n0 < 2 {
        return Err("the first stage needs at least two replications".into());
    }
    if !(delta > 0.0 && delta.is_finite()) {
        return Err("the smallest difference that matters must be above zero".into());
    }
    if candidates.is_empty() {
        return Err("no alternatives to choose from".into());
    }
    let r = candidates
        .iter()
        .map(|&i| values[i].len())
        .min()
        .unwrap_or(0);
    if r < n0 {
        return Err(format!(
            "each alternative needs the first stage's {n0} replications, and one has {r}"
        ));
    }
    if candidates
        .iter()
        .any(|&i| values[i][..r].iter().any(|v| !v.is_finite()))
    {
        return Err("the result has no value in some replications, so it can't rank them".into());
    }
    let mean = |i: usize| sign * values[i][..r].iter().sum::<f64>() / r as f64;
    let mut by_mean: Vec<usize> = candidates.to_vec();
    by_mean.sort_by(|&a, &b| mean(b).total_cmp(&mean(a)));
    if candidates.len() == 1 {
        return Ok(Step {
            survivors: by_mean,
            next: None,
            most: r as u32,
        });
    }

    // h² from the first stage's size and how many alternatives started.
    let k = k0.max(2) as f64;
    let n = n0 as f64;
    let h2 = (n - 1.0) * ((2.0 * alpha / (k - 1.0)).powf(-2.0 / (n - 1.0)) - 1.0);
    // The variance of each pair's difference over the first stage.
    let s2 = |i: usize, l: usize| {
        let d: Vec<f64> = (0..n0).map(|j| values[i][j] - values[l][j]).collect();
        let m = d.iter().sum::<f64>() / n;
        d.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (n - 1.0)
    };
    let rf = r as f64;
    let mut survivors = Vec::new();
    let mut most = 0u32;
    for &i in &by_mean {
        let mut keep = true;
        for &l in candidates.iter().filter(|&&l| l != i) {
            let need = h2 * s2(i, l) / (delta * delta);
            most = most.max(need.floor() as u32 + 1);
            let w = (delta / (2.0 * rf) * (need - rf)).max(0.0);
            if mean(i) < mean(l) - w {
                keep = false;
            }
        }
        if keep {
            survivors.push(i);
        }
    }
    // Past every pair's need, W is zero: the best mean wins.
    let next = if survivors.len() <= 1 || r as u32 >= most {
        survivors.truncate(1);
        None
    } else if r as u32 >= limit {
        None
    } else {
        Some((2 * r as u32).min(most).min(limit))
    };
    Ok(Step {
        survivors,
        next,
        most,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use simulancer_engine::rng::Rng;

    /// Normal draws by Box-Muller, from the engine's generator.
    fn normal(rng: &mut Rng) -> f64 {
        let u = 1.0 - rng.open01();
        let v = rng.open01();
        (-2.0 * u.ln()).sqrt() * (2.0 * std::f64::consts::PI * v).cos()
    }

    /// Runs KN to the end on alternatives with these means (sd 1, common
    /// noise shared by all, as with common random numbers), doubling stages.
    fn select(means: &[f64], seed: u64) -> (usize, u32) {
        let mut rng = Rng::stream(seed, 1, "kn");
        let mut values: Vec<Vec<f64>> = vec![Vec::new(); means.len()];
        let mut add = |values: &mut Vec<Vec<f64>>, upto: usize| {
            while values[0].len() < upto {
                let shared = normal(&mut rng);
                for (v, m) in values.iter_mut().zip(means) {
                    v.push(m + shared + normal(&mut rng));
                }
            }
        };
        let (n0, k0) = (10, means.len());
        add(&mut values, n0);
        let mut alive: Vec<usize> = (0..k0).collect();
        loop {
            let setup = Setup {
                n0,
                k0,
                sign: 1.0,
                delta: 0.5,
                alpha: 0.05,
                limit: 100_000,
            };
            let s = step(&values, &alive, setup).unwrap();
            alive = s.survivors.clone();
            match s.next {
                None => return (alive[0], values[0].len() as u32),
                Some(n) => add(&mut values, n as usize),
            }
        }
    }

    #[test]
    fn finds_the_best_at_least_as_often_as_promised() {
        // The best is ahead by exactly delta: the hardest case KN covers.
        let means = [0.0, 0.0, 0.0, 0.0, 0.5];
        let right = (0..200).filter(|&seed| select(&means, seed).0 == 4).count();
        assert!(right >= 190, "found the best {right} times in 200");
    }

    #[test]
    fn stops_early_when_the_best_is_far_ahead() {
        let (best, replications) = select(&[0.0, 0.2, 5.0], 7);
        assert_eq!(best, 2);
        assert_eq!(replications, 10, "the first stage is enough");
    }

    #[test]
    fn lower_is_better_and_one_candidate() {
        let values = vec![vec![1.0, 2.0, 1.5], vec![9.0, 9.5, 8.0]];
        // A small difference that matters needs more replications…
        let s = step(
            &values,
            &[0, 1],
            Setup {
                n0: 3,
                k0: 2,
                sign: -1.0,
                delta: 0.1,
                alpha: 0.05,
                limit: 1000,
            },
        )
        .unwrap();
        assert_eq!((s.survivors.clone(), s.next), (vec![0, 1], Some(6)));
        // …a large one doesn't.
        let s = step(
            &values,
            &[0, 1],
            Setup {
                n0: 3,
                k0: 2,
                sign: -1.0,
                delta: 2.0,
                alpha: 0.05,
                limit: 1000,
            },
        )
        .unwrap();
        assert_eq!((s.survivors, s.next), (vec![0], None));
        let one = step(
            &values,
            &[1],
            Setup {
                n0: 3,
                k0: 2,
                sign: -1.0,
                delta: 0.1,
                alpha: 0.05,
                limit: 1000,
            },
        )
        .unwrap();
        assert_eq!((one.survivors, one.next), (vec![1], None));
        assert!(
            step(
                &values,
                &[0, 1],
                Setup {
                    n0: 1,
                    k0: 2,
                    sign: 1.0,
                    delta: 0.1,
                    alpha: 0.05,
                    limit: 10
                }
            )
            .is_err()
        );
        assert!(
            step(
                &values,
                &[0, 1],
                Setup {
                    n0: 3,
                    k0: 2,
                    sign: 1.0,
                    delta: 0.0,
                    alpha: 0.05,
                    limit: 10
                }
            )
            .is_err()
        );
    }
}
