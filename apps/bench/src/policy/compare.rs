//! All choices next to each other, and whether the rule was worth it.

use super::clicks::{Clicks, Origin};
use super::replay::{Bill, Choice, ReplayError, World, replay};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// It cost less than always keeping and less than always deleting.
    BeatsBoth,
    /// These fixed choices cost as little as the rule, or less.
    DoesNotBeat(Vec<Choice>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comparison {
    pub origin: Origin,
    pub about: String,
    pub world: World,
    /// In the order of `Choice::ALL`.
    pub bills: Vec<(Choice, Bill)>,
    pub verdict: Verdict,
    /// Room was short with one of the real choices. `BestPossible` had room for everybody, so then it is
    /// less than anybody could reach.
    pub best_is_out_of_reach: bool,
}

/// What is printed and published, as Markdown.
impl fmt::Display for Comparison {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        let costs = &self.world.costs;
        let clicks = match self.origin {
            Origin::Invented => "The clicks are invented: nobody clicked like this.",
            Origin::Recorded => "The clicks are recorded.",
        };
        writeln!(to, "{}\n\n{clicks}", self.about)?;
        writeln!(
            to,
            "One waited second costs as much as {} GiB of memory for one second. Room for {} awake forks.\n",
            Tenths::of(u128::from(costs.waiting_bytes), 1 << 30),
            self.world.places
        )?;
        writeln!(
            to,
            "| Choice | Awake, s | Asleep, s | Woken | New | Turned away | Waited, s | Cost, GiB x s |"
        )?;
        writeln!(to, "|---|---|---|---|---|---|---|---|")?;
        for (choice, bill) in &self.bills {
            writeln!(
                to,
                "| {choice} | {} | {} | {} | {} | {} | {} | {} |",
                bill.awake_seconds,
                bill.asleep_seconds,
                bill.woken,
                bill.started,
                bill.turned_away,
                Tenths::of(bill.waited(costs).as_millis(), 1000),
                Tenths::of(bill.cost(costs), 1000 << 30),
            )?;
        }
        writeln!(to, "\n**{}**", self.verdict)?;
        if self.guesses_were_cheaper() {
            writeln!(
                to,
                "The guesses from before cost as little as the rule, or less."
            )?;
        }
        if self.best_is_out_of_reach {
            writeln!(
                to,
                "Room was short, and the best possible has room for everybody. So it is out of reach here."
            )?;
        }
        if self.bills.iter().any(|(_, bill)| bill.turned_away > 0) {
            writeln!(
                to,
                "The cost says nothing about those who were turned away."
            )?;
        }
        Ok(())
    }
}

impl Comparison {
    fn guesses_were_cheaper(&self) -> bool {
        let cost = |wanted| {
            let found = self.bills.iter().find(|(choice, _)| *choice == wanted);
            found.map(|(_, bill)| bill.cost(&self.world.costs))
        };
        cost(Choice::Guesses) <= cost(Choice::Rule)
    }
}

impl fmt::Display for Verdict {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BeatsBoth => write!(to, "The rule beats both fixed choices."),
            Self::DoesNotBeat(choices) => {
                let names: Vec<_> = choices.iter().map(Choice::to_string).collect();
                write!(to, "The rule does not beat: {}.", names.join(", "))
            }
        }
    }
}

/// With one digit after the point, rounded.
struct Tenths(u128);

impl Tenths {
    fn of(amount: u128, unit: u128) -> Self {
        Self((amount.saturating_mul(10).saturating_add(unit / 2)) / unit)
    }
}

impl fmt::Display for Tenths {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(to, "{}.{}", self.0 / 10, self.0 % 10)
    }
}

pub fn compare(clicks: &Clicks, world: &World) -> Result<Comparison, ReplayError> {
    let rule = replay(clicks, Choice::Rule, world)?.cost(&world.costs);
    let mut bills = Vec::new();
    let mut not_beaten = Vec::new();
    for choice in Choice::ALL {
        let bill = replay(clicks, choice, world)?;
        let is_fixed = matches!(choice, Choice::AlwaysKeep | Choice::AlwaysDelete);
        if is_fixed && bill.cost(&world.costs) <= rule {
            not_beaten.push(choice);
        }
        bills.push((choice, bill));
    }
    Ok(Comparison {
        origin: clicks.origin,
        about: clicks.about.clone(),
        world: *world,
        best_is_out_of_reach: bills.iter().any(|(_, bill)| bill.was_full),
        bills,
        verdict: match not_beaten.is_empty() {
            true => Verdict::BeatsBoth,
            false => Verdict::DoesNotBeat(not_beaten),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    use yours_fleet::policy::Costs;

    const CHEAPER_BEFORE: &str = "The guesses from before cost as little as the rule, or less";

    fn world(places: usize, waiting_bytes: u64) -> World {
        World {
            costs: Costs {
                memory_bytes: 22 << 20,
                disk_bytes: 64 << 20,
                sleep_bytes: 192 << 20,
                disk_per_memory: 50,
                wake: Duration::from_millis(112),
                start: Duration::from_millis(294),
                waiting_bytes,
            },
            places,
            pass_every: Duration::from_secs(60),
        }
    }

    /// The verdict is only about the two fixed choices. So this has a sentence of its own, or the output
    /// would sound like a win.
    #[test]
    fn the_output_says_when_the_guesses_from_before_were_cheaper() {
        let clicks = Clicks::read(include_str!("clicks/rush.jsonl")).unwrap();
        let text = |waiting_bytes| {
            let comparison = compare(&clicks, &world(25, waiting_bytes)).unwrap();
            comparison.to_string()
        };
        assert!(text(240 << 30).contains(CHEAPER_BEFORE));
        assert!(!text(60 << 30).contains(CHEAPER_BEFORE));
    }

    /// Otherwise it would not be a line that nothing can go under.
    #[test]
    fn the_best_possible_turns_nobody_away_when_all_places_are_held() {
        let head = r#"{"format":1,"origin":"invented","about":"two at once","ends":100}"#;
        let visits = r#"{"at":0,"who":"ana","until":100}
{"at":50,"who":"ben"}"#;
        let clicks = Clicks::read(&format!("{head}\n{visits}")).unwrap();
        let bill = |choice| replay(&clicks, choice, &world(1, 60 << 30)).unwrap();
        let everybody = Bill {
            awake_seconds: 100,
            started: 2,
            ..Bill::default()
        };
        assert_eq!(bill(Choice::BestPossible), everybody);
        assert_eq!(bill(Choice::Rule).turned_away, 1);
    }
}
