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
    judge: SimId,
    accused: SimId,
    offence: Offence,
    heard: procedure::Heard,
    evidence: f32,
    likely: &'static str,
    follow: Vec<FollowUp>,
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

pub(super) fn hold(w: &mut World, judge: SimId, accused: SimId, offence: Offence, heard: procedure::Heard, evidence: f32) -> Option<Verdict> {
    if !crate::living::is(w, judge) || judge == accused { return None; }
    let likely = usual(w, &offence, judge, accused, None);
    let cases = &mut w.living.as_mut()?.cases;
    if cases.automatic { return None; }
    cases.next += 1;
    let number = cases.next;
    cases.pending.push(Case { number, tribe: w.tribe.id, month: w.month, judge, accused, offence, heard, evidence, likely, follow: vec![] });
    Some(Verdict::Waiting(number))
}

impl Case {
    fn gravity(&self) -> u32 {
        match self.offence.deed {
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
        let here = |id| w.sim(id).alive && w.tribes[t].members.contains(&id);
        here(self.judge) && here(self.accused) && w.tribes[t].chief != Some(self.accused)
            && (matches!(self.offence.deed, Deed::Killing) || here(self.offence.victim))
    }

    fn repay(&self, w: &World) -> bool {
        wrongs::on(w) && (self.offence.deed.taken().is_some_and(|n| n > 0.0) || matches!(self.offence.deed, Deed::Land(_)))
    }

    fn describe(&self, w: &World) -> String {
        let who = |x| {
            if x == self.judge { return "you".to_string(); }
            let mut name = w.sim(x).name.clone();
            if social::close_kin(w.sim(self.judge), w.sim(x)) { name.push_str(" (your kin)"); }
            if social::patrons_of(w, x).any(|p| p == self.judge) { name.push_str(" (follows you)"); }
            name
        };
        let proof = if self.evidence >= DOCUMENT { "There is a written record" }
            else if self.evidence >= TESTIMONY { "Someone gave testimony" }
            else if self.evidence <= SUSPICION { "There is only suspicion" }
            else if self.evidence > WORD { "There is some written support" }
            else { "One word against another" };
        let victim = self.offence.victim;
        let by = if matches!(self.offence.deed, Deed::Killing) { format!("in the death of {}", who(victim)) }
            else if victim == self.judge { "and you were the one wronged".into() }
            else { format!("on the word of {}", who(victim)) };
        let likely = self.likely;
        format!("{} stands accused of {} {by}. {proof}. Left to custom, {:.1}% chance of conviction. Custom would likely give {likely}.",
            who(self.accused), self.offence.deed.name(), self.heard.p * 100.0)
    }

    /// Returns what came of it for the accused.
    fn decide(self, w: &mut World, answer: Option<Act>) -> &'static str {
        let guilty = answer.map_or_else(|| w.rng.gen_bool(self.heard.p as f64), |d| !matches!(d, Act::Acquit(_)));
        procedure::judged(w, &self.heard, guilty == (self.accused == self.offence.culprit));
        let was = Done::of(w, self.accused);
        let v = verdict(w, &self.offence, self.judge, self.accused, None, guilty, matches!(answer, Some(Act::Repay(_))));
        let came = Done::of(w, self.accused).since(&was);
        for f in self.follow { f(w, v); }
        came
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
            Act::Acquit(_) => Ok("The wronged may bear a grudge.".into()),
            _ => Ok(c.describe(w)),
        }
    }

    pub(crate) fn empty(&self) -> bool { self.pending.is_empty() }

    pub(crate) fn hides(&self, e: &crate::world::ChronicleEvent) -> bool {
        e.kind == crate::world::ChronicleKind::Blood && self.pending.iter().any(|c| c.month == e.month
            && [c.offence.victim, c.offence.culprit, c.accused].iter().any(|&x| e.text.contains(&person(x))))
    }
}

pub(crate) fn told<'a>(w: &World, e: &'a crate::world::ChronicleEvent) -> &'a str {
    if w.living.as_ref().is_some_and(|l| l.cases.hides(e)) { "The case awaits judgment" } else { &e.text }
}

pub(crate) fn answer(w: &mut World, n: u32, d: Act) -> String {
    let cases = &mut w.living.as_mut().unwrap().cases;
    let i = cases.pending.iter().position(|c| c.number == n).unwrap();
    let c = cases.pending.remove(i);
    let who = person(c.accused);
    let came = c.decide(w, Some(d));
    match d {
        Act::Acquit(_) => format!("You let {who} go"),
        Act::Repay(_) => format!("You ordered {who} to give back what was taken. {came}"),
        _ => format!("You found {who} guilty. {came}"),
    }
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
