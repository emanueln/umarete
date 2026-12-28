//! Only a case that reached the player's own judgment waits. Keep the evidence, the
//! usual roll and what the caller still has to do when the verdict comes back.
use super::*;
use crate::living::Deed as Act;
use std::fmt;

const LIMIT: usize = 4;
type FollowUp = Box<dyn FnOnce(&mut World, Verdict) + Send + Sync>;

#[derive(Default)]
pub(crate) struct Cases {
    pub automatic: bool,
    next: u32,
    pending: Vec<Case>,
}

impl fmt::Debug for Cases {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.pending.iter().map(|c| c.number)).finish()
    }
}

struct Case {
    number: u32,
    tribe: u32,
    month: u32,
    matter: Matter,
    follow: Vec<FollowUp>,
}

enum Matter {
    Crime(Trial, &'static str),
    Plea(Plea),
}

type Ruling = Box<dyn FnOnce(&mut World, Option<bool>) + Send + Sync>;

/// A dispute with its own remedies. Keep the same place in the queue and
/// the same deadline as an accusation, even for a plea to an overlord.
struct Plea {
    judge: SimId,
    gravity: u32,
    words: [&'static str; 2],
    story: String,
    stands: Box<dyn Fn(&World) -> bool + Send + Sync>,
    rule: Ruling,
}

pub(crate) fn waits(w: &World, judge: SimId) -> bool {
    crate::living::is(w, judge) && !w.living.as_ref().unwrap().cases.automatic
}

pub(crate) fn plea(w: &mut World, judge: SimId, gravity: u32, words: [&'static str; 2], story: String,
    stands: impl Fn(&World) -> bool + Send + Sync + 'static, rule: impl FnOnce(&mut World, Option<bool>) + Send + Sync + 'static) {
    let plea = Plea { judge, gravity, words, story, stands: Box::new(stands), rule: Box::new(rule) };
    queue(w, Matter::Plea(plea));
}

fn queue(w: &mut World, matter: Matter) -> u32 {
    let cases = &mut w.living.as_mut().unwrap().cases;
    cases.next += 1;
    let number = cases.next;
    cases.pending.push(Case { number, tribe: w.tribe.id, month: w.month, matter, follow: vec![] });
    number
}

impl Verdict {
    /// Do this now unless the judge has yet to speak.
    pub(crate) fn then(self, world: &mut World, f: impl FnOnce(&mut World, Verdict) + Send + Sync + 'static) {
        if let Verdict::Waiting(n) = self {
            let cases = &mut world.living.as_mut().unwrap().cases;
            cases.pending.iter_mut().find(|c| c.number == n).unwrap().follow.push(Box::new(f));
        } else {
            f(world, self);
        }
    }
}

/// Keep the bench that heard the evidence. On appeal the loser has already
/// paid, and it is the first bench's standing that hangs on the answer.
#[derive(Clone, Copy)]
pub(super) struct Trial {
    pub judge: SimId,
    pub accused: SimId,
    pub offence: Offence,
    pub heard: procedure::Heard,
    pub evidence: f32,
    pub seat: Option<courts::Seat>,
    pub partial: f32,
    pub appeal: Option<(courts::Seat, bool)>,
}

impl Trial {
    pub(super) fn hear(self, w: &mut World) -> Verdict {
        if self.heard.decided.is_some() || !waits(w, self.judge) || self.judge == self.accused {
            return self.decide(w, None);
        }
        let likely = usual(w, &self.offence, self.judge, self.accused, self.seat.as_ref());
        Verdict::Waiting(queue(w, Matter::Crime(self, likely)))
    }

    fn decide(self, w: &mut World, answer: Option<Act>) -> Verdict {
        let Self { judge, accused, offence, heard, evidence, partial, seat, appeal } = self;
        let guilty = match answer {
            Some(d) => !matches!(d, Act::Acquit(_)),
            None if appeal.is_some() => courts::rehear(w, heard.p),
            None => heard.decided.unwrap_or_else(|| w.rng.gen_bool(heard.p as f64)),
        };
        if let Some((lower, first)) = appeal {
            courts::appealed(w, &lower, &seat.unwrap(), guilty == first, (accused, matches!(offence.deed, Deed::Killing)), guilty);
        } else {
            let right = guilty == (accused == offence.culprit);
            procedure::judged(w, &heard, right);
            if let Some(lower) = seat {
                courts::judged(w, &lower, right);
                if heard.decided.is_none() && let Some(higher) = courts::appeal(w, &lower, accused, offence.culprit, offence.victim, guilty) {
                    let p = chance(w, higher.judge, Some(&higher), &offence, accused, evidence, partial);
                    let trial = Self { judge: higher.judge, seat: Some(higher), heard: procedure::Heard::plain(p), appeal: Some((lower, guilty)), ..self };
                    return trial.hear(w);
                }
            }
        }
        verdict(w, &offence, judge, accused, seat.as_ref(), guilty, matches!(answer, Some(Act::Repay(_))))
    }
}

impl Case {
    fn gravity(&self) -> u32 {
        let trial = match &self.matter {
            Matter::Plea(p) => return p.gravity,
            Matter::Crime(trial, _) => trial,
        };
        match trial.offence.deed {
            Deed::Killing => 6,
            Deed::Attempt | Deed::Abduction | Deed::Treason => 5,
            Deed::Beating | Deed::Skimmed(_) => 4,
            d if d.taken().is_some_and(|n| n >= GRAVE_THEFT) => 3,
            d if d.theft_value().is_some() => 1,
            _ => 2,
        }
    }

    fn here(&self, w: &World) -> bool {
        let Some(t) = w.tribe_index(self.tribe) else { return false };
        let trial = match &self.matter {
            Matter::Plea(p) => return w.sim(p.judge).alive && (p.stands)(w),
            Matter::Crime(trial, _) => trial,
        };
        let here = |id| w.sim(id).alive && w.tribes[t].members.contains(&id);
        here(trial.judge) && here(trial.accused) && w.tribes[t].chief != Some(trial.accused)
            && (matches!(trial.offence.deed, Deed::Killing) || here(trial.offence.victim))
    }

    fn repay(&self, w: &World) -> bool {
        let Matter::Crime(trial, _) = &self.matter else { return false };
        wrongs::on(w) && (trial.offence.deed.taken().is_some_and(|n| n > 0.0) || matches!(trial.offence.deed, Deed::Land(_)))
    }

    fn describe(&self, w: &World) -> String {
        let (trial, likely) = match &self.matter {
            Matter::Plea(p) => return p.story.clone(),
            Matter::Crime(trial, likely) => (trial, likely),
        };
        let who = |x| {
            if x == trial.judge { return "you".to_string(); }
            let mut name = w.sim(x).name.clone();
            if social::close_kin(w.sim(trial.judge), w.sim(x)) { name.push_str(" (your kin)"); }
            if social::patrons_of(w, x).any(|p| p == trial.judge) { name.push_str(" (follows you)"); }
            name
        };
        let proof = if trial.evidence >= DOCUMENT { "There is a written record" }
            else if trial.evidence >= TESTIMONY { "Someone gave testimony" }
            else if trial.evidence <= SUSPICION { "There is only suspicion" }
            else if trial.evidence > WORD { "There is some written support" }
            else { "One word against another" };
        let victim = trial.offence.victim;
        let by = if matches!(trial.offence.deed, Deed::Killing) { format!("in the death of {}", who(victim)) }
            else if victim == trial.judge { "and you were the one wronged".into() }
            else { format!("on the word of {}", who(victim)) };
        let opening = match trial.appeal {
            Some((_, true)) => "The accused appeals a conviction. ",
            Some((_, false)) => "The accuser appeals an acquittal. ",
            None => "",
        };
        format!("{opening}{} stands accused of {} {by}. {proof}. Left to custom, {:.1}% chance of conviction. Custom would likely give {likely}.",
            who(trial.accused), trial.offence.deed.name(), trial.heard.p * 100.0)
    }

    fn decide(self, w: &mut World, answer: Option<Act>) -> String {
        let trial = match self.matter {
            Matter::Plea(p) => {
                let yes = answer.map(|d| matches!(d, Act::Guilty(_)));
                (p.rule)(w, yes);
                return format!("Case {} · {}", self.number, p.words[yes.unwrap_or(false) as usize]);
            }
            Matter::Crime(trial, _) => trial,
        };
        let was = Done::of(w, trial.accused);
        let v = trial.decide(w, answer);
        let came = if v == Verdict::Acquitted { "They went free" } else { Done::of(w, trial.accused).since(&was) };
        for f in self.follow { f(w, v); }
        let Some(d) = answer else { return String::new() };
        let who = person(trial.accused);
        if matches!(d, Act::Acquit(_)) == (v == Verdict::Convicted) {
            return format!("A higher bench overturned your verdict on {who}. {came}");
        }
        match d {
            Act::Acquit(_) => format!("You let {who} go"),
            Act::Repay(_) => format!("You ordered {who} to give back what was taken. {came}"),
            _ => format!("You found {who} guilty. {came}"),
        }
    }

}

/// What has been done to people by way of punishment, to tell what one sentence came to.
struct Done { alive: bool, bound: bool, defied: u32, exiled: u32, cast_out: u32, beaten: u32, maimed: u32, fined: u32 }

impl Done {
    fn of(w: &World, id: SimId) -> Self {
        let all = |form: Sentence| w.stats.wrongs.sentences.iter().map(|s| s[form as usize]).sum();
        let (s, t) = (w.sim(id), &w.stats);
        Self { alive: s.alive, bound: s.is_bound(w.month), defied: t.judgments_defied, exiled: t.exiled, cast_out: t.cast_out,
            beaten: t.beatings, maimed: all(Sentence::Maiming), fined: all(Sentence::Fine) }
    }

    fn since(&self, was: &Self) -> &'static str {
        if was.alive && !self.alive { "They died for it" }
        else if self.exiled > was.exiled { "They must leave your people" }
        else if self.cast_out > was.cast_out { "They no longer follow you" }
        else if self.maimed > was.maimed { "They were maimed" }
        else if self.bound && !was.bound { "They must work off what they owe" }
        else if self.beaten > was.beaten { "They were beaten" }
        else if self.fined > was.fined { "They were fined" }
        else if self.defied > was.defied { "Their camp would not let them be punished" }
        else { "They had only to make it good" }
    }
}

impl Cases {
    pub(crate) fn label(&self, n: u32, yes: bool) -> Option<&'static str> {
        match &self.pending.iter().find(|c| c.number == n)?.matter {
            Matter::Plea(p) => Some(p.words[yes as usize]),
            Matter::Crime(..) => None,
        }
    }

    pub(crate) fn deeds(&self, w: &World) -> Vec<Act> {
        let mut out = vec![];
        for c in self.pending.iter().filter(|c| c.here(w)) {
            out.push(Act::Guilty(c.number));
            if c.repay(w) { out.push(Act::Repay(c.number)); }
            out.push(Act::Acquit(c.number));
        }
        out.push(Act::Hear(self.automatic));
        out
    }

    pub(crate) fn offer(&self, w: &World, n: u32, d: Act) -> Result<String, String> {
        let c = self.pending.iter().find(|c| c.number == n && c.here(w)).ok_or("there is no such case to hear")?;
        match d {
            Act::Repay(_) if !c.repay(w) => Err("repayment alone is not a sentence here".into()),
            Act::Repay(_) => Ok("Any shortfall may cost them their freedom.".into()),
            Act::Acquit(_) if matches!(c.matter, Matter::Plea(_)) => Ok(c.describe(w)),
            Act::Acquit(_) => Ok("The wronged may bear a grudge.".into()),
            _ => Ok(c.describe(w)),
        }
    }

    pub(crate) fn empty(&self) -> bool { self.pending.is_empty() }

    pub(crate) fn hides(&self, e: &crate::world::ChronicleEvent) -> bool {
        e.kind == crate::world::ChronicleKind::Blood && self.pending.iter().any(|c| c.month == e.month
            && matches!(&c.matter, Matter::Crime(t, _) if [t.offence.victim, t.offence.culprit, t.accused].iter().any(|&x| e.text.contains(&person(x)))))
    }
}

pub(crate) fn told<'a>(w: &World, e: &'a crate::world::ChronicleEvent) -> &'a str {
    if w.living.as_ref().is_some_and(|l| l.cases.hides(e)) { "The case awaits judgment" } else { &e.text }
}

pub(crate) fn answer(w: &mut World, n: u32, d: Act) -> String {
    let cases = &mut w.living.as_mut().unwrap().cases;
    let i = cases.pending.iter().position(|c| c.number == n).unwrap();
    let c = cases.pending.remove(i);
    let t = w.tribe_index(c.tribe).unwrap();
    w.activate(t);
    let text = c.decide(w, Some(d));
    w.activate(t);
    text
}

/// At the pause keep the gravest four. At the next dawn decide any still waiting.
pub(crate) fn leave(w: &mut World, all: bool) -> usize {
    let Some(l) = w.living.as_mut() else { return 0 };
    let mut pending = std::mem::take(&mut l.cases.pending);
    if pending.is_empty() { return 0; }
    pending.retain(|c| c.here(w));
    pending.sort_by_key(|c| std::cmp::Reverse(c.gravity()));
    let keep = if all { 0 } else { pending.len().min(LIMIT) };
    let rest = pending.split_off(keep);
    let more = !rest.is_empty();
    let cases = &mut w.living.as_mut().unwrap().cases;
    cases.pending = pending;
    let was = std::mem::replace(&mut cases.automatic, true);
    for c in rest {
        if !c.here(w) { continue; }
        let t = w.tribe_index(c.tribe).unwrap();
        w.activate(t);
        c.decide(w, None);
        w.activate(t);
    }
    if more { crate::living::settle(w); }
    w.living.as_mut().unwrap().cases.automatic = was;
    keep
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{courts::{Bench, Seat}, living, world::Config};

    #[test]
    fn an_appeal_waits_for_the_higher_judge_and_only_then_counts() {
        for answer in [true, false] {
            let mut w = World::new(Config { courts: true, crime: true, ..Config::bare() }, 3);
            let m = w.tribes[0].members.clone();
            for &id in &m { w.sim_mut(id).age = 300; }
            living::act(&mut w, crate::god::Act::Live(Some(m[0]))).unwrap();
            let lower = Seat { bench: Bench::Lord, judge: m[1], trained: false };
            let seat = Seat { bench: Bench::Crown, judge: m[0], trained: false };
            let offence = Offence { victim: m[2], culprit: m[3], deed: Deed::Food(0.1), noticed: 1.0, exposed: 0.0 };
            let trial = Trial { judge: m[0], accused: m[3], offence, heard: procedure::Heard::plain(0.0), evidence: WORD,
                seat: Some(seat), partial: 1.0, appeal: Some((lower, true)) };
            w.activate(0);
            assert_eq!(trial.hear(&mut w), Verdict::Waiting(1));
            w.activate(0);
            living::offered(&w, Act::Acquit(1));
            assert_eq!(w.stats.courts.overturned, 0);
            if answer {
                living::act(&mut w, crate::god::Act::Do(Act::Acquit(1))).unwrap();
            } else {
                leave(&mut w, true);
            }
            assert_eq!(w.stats.courts.overturned, 1);
            assert!(living::act(&mut w, crate::god::Act::Do(Act::Guilty(1))).is_err());
        }
    }
}
