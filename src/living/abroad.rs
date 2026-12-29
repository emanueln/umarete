//! What one ruler can ask of another. A proposal from abroad lasts until the next month.
//! Left to themselves two rulers have a small chance of coming to terms each month. One who
//! sends to ask gets a year of those chances at once, and has their answer for that year.
use super::*;
use crate::{letters, statecraft, tribute};

const YEAR: u32 = 12;

#[derive(Debug, Default)]
pub(super) struct Talks {
    incoming: Vec<(Deed, SimId)>,
    waiting: Vec<(Deed, SimId)>,
    tried: BTreeMap<(u32, bool), u32>,
}

impl Talks {
    pub(super) fn next(self) -> Self { Self { waiting: self.incoming, incoming: vec![], tried: self.tried } }

    fn asked(&self, d: Deed, chief: Option<SimId>) -> bool {
        self.waiting.iter().any(|&(offer, by)| d == offer && Some(by) == chief)
    }
}

/// Both rulers would agree. If one is played the other has only asked.
pub(crate) fn asked(w: &mut World, a: usize, b: usize, pair: Option<(SimId, SimId)>) -> bool {
    let Some(l) = w.living.as_mut() else { return false };
    let (b, pair) = if w.tribes[a].chief == Some(l.who) { (b, pair) }
        else if w.tribes[b].chief == Some(l.who) { (a, pair.map(|(x, y)| (y, x))) }
        else { return false };
    let them = w.tribes[b].id;
    let d = pair.map_or(Peace(them), |(x, y)| Match(them, x, y));
    l.abroad.incoming.push((d, w.tribes[b].chief.unwrap()));
    l.proposed = true;
    let what = pair.map_or("a treaty".into(), |(x, y)| format!("a marriage between {} and {}", person(x), person(y)));
    l.tidings.push((w.month + 1, 1, format!("The {} proposed {what}. Answer under World this month", people(them))));
    true
}

/// Tribe `a` demands that tribe `b` pay it. If the ruler of `b` is played it waits for their answer.
pub(crate) fn demanded(w: &mut World, a: usize, b: usize) -> bool {
    let Some(l) = w.living.as_mut().filter(|l| w.tribes[b].chief == Some(l.who)) else { return false };
    l.proposed = true;
    l.tidings.push((w.month + 1, -1, format!("The {} demanded that you pay them tribute. Answer under World this month: they will take silence for a refusal", people(w.tribes[a].id))));
    true
}

pub(super) fn deeds(w: &World, l: &Living, a: usize, b: usize) -> Vec<Deed> {
    let (us, them) = (&w.tribes[a], &w.tribes[b]);
    if us.chief != Some(l.who) { return vec![]; }
    let id = them.id;
    let mut ds = vec![];
    if them.pays_to.is_some_and(|p| p.to == us.id) { ds.push(Free(id)); }
    if us.pays_to.is_some_and(|p| p.to == id) { ds.push(Defy(id)); }
    if crate::submission::waits(w, id, us.id) { ds.push(Submit(id)); }
    if letters::sworn(w, us.id, id).is_some() { ds.push(Breach(id)); }
    else {
        ds.push(Peace(id));
        if l.abroad.asked(Peace(id), them.chief) { ds.push(Decline(id, false)); }
    }
    if let Some(c) = them.chief && statecraft::on(w) && !statecraft::wed(w, us.id, id) {
        let foreign = statecraft::eligible(w, b, false);
        for x in statecraft::eligible(w, a, false) {
            for &y in &foreign {
                if statecraft::pair(w, [l.who, c], x, y) {
                    let d = Match(id, x, y);
                    if l.abroad.asked(d, Some(c)) { ds.extend([d, Decline(id, true)]); return ds; }
                    ds.push(d);
                }
            }
        }
    }
    ds
}

pub(super) fn offer(w: &World, l: &Living, a: usize, id: u32, d: Deed) -> Result<Offer, String> {
    let b = w.tribe_index(id).filter(|&b| b != a).ok_or("choose another people")?;
    let (us, them) = (&w.tribes[a], &w.tribes[b]);
    require(us.chief == Some(l.who), "only the ruler can give that word")?;
    require(them.outcast.is_none() && intertribal::neighbours_of(w, a).contains(&b), "they live too far away")?;
    let mut o = Offer::default();
    let sworn = letters::sworn(w, us.id, id).is_some();
    match d {
        Free(_) => {
            require(them.pays_to.is_some_and(|p| p.to == us.id), "they do not pay you directly")?;
            o.says = "They will owe you nothing. Any hostage may go home.".into();
        }
        Defy(_) => {
            require(us.pays_to.is_some_and(|p| p.to == id), "you do not pay them")?;
            o.says = "They will resent the breach.".into();
            if let Some(x) = statecraft::hostage(w, us.id, id).filter(|&x| statecraft::on(w) && w.sim(x).alive && them.members.contains(&x)) {
                let risk = them.chief.is_some_and(|c| w.sim(c).alive && statecraft::threatens(w, b, c));
                let how = if risk { "has a 60% chance of being put to death" } else { "will be spared" };
                o.says.push_str(&format!(" Your hostage {} {how}.", w.sim(x).name));
            }
        }
        Submit(_) => {
            require(crate::submission::waits(w, id, us.id), "they have demanded nothing of you")?;
            require(tribute::could_bind(w, b, a), "no such bond could hold between you")?;
            o.says = "They have demanded it. You would pay them tribute, and those you pay now nothing more. If you don't answer they may go to war.".into();
        }
        Breach(_) => {
            require(sworn, "you have sworn no peace with them")?;
            o.says = "They will resent it. Others may trust your word less.".into();
        }
        Decline(_, marriage) => {
            require(l.abroad.waiting.iter().any(|&(p, c)| Some(c) == them.chief && matches!(p, Peace(t) if !marriage && t == id)
                || Some(c) == them.chief && matches!(p, Match(t, ..) if marriage && t == id)), "they have made no such offer")?;
        }
        Peace(_) | Match(..) => {
            let c = them.chief.filter(|&c| w.sim(c).alive).ok_or("they have no ruler")?;
            let asked = l.abroad.asked(d, Some(c));
            let again = l.abroad.tried.get(&(id, matches!(d, Match(..)))).map_or(0, |m| (m + YEAR).saturating_sub(w.month));
            require(asked || again == 0, &format!("they have given their answer. Ask again in {again} months"))?;
            let p = if let Match(_, x, y) = d {
                require(statecraft::on(w) && !statecraft::wed(w, us.id, id), "there is no call for a marriage")?;
                require(statecraft::eligible(w, a, false).contains(&x) && statecraft::eligible(w, b, false).contains(&y)
                    && statecraft::pair(w, [l.who, c], x, y), "these two cannot marry")?;
                let (who, to) = if statecraft::leaves(w, [l.who, c], x, y) { (x, &them.name) } else { (y, &us.name) };
                o.says = format!("{} would join the {to}.", w.sim(who).name);
                statecraft::match_odds(w.relation(us.id, id))
            } else {
                require(!sworn, "you have already sworn peace")?;
                require(letters::pact(w, a, b), "both peoples need scribes who can keep the treaty")?;
                o.says = "Both rulers give their word in writing.".into();
                letters::peace_odds(w, us.id, id)
            };
            if asked { o.says.insert_str(0, "They have asked. Accept this month. "); }
            else {
                let p = p.ok_or("relations are too poor")?;
                o.odds = Some(1.0 - (0..YEAR).fold(1.0, |no, _| no * (1.0 - p)));
            }
        }
        _ => unreachable!(),
    }
    Ok(o)
}

pub(super) fn give(w: &mut World, a: usize, id: u32, d: Deed, o: Offer) -> Result<String, String> {
    let b = w.tribe_index(id).unwrap();
    let us = w.tribes[a].id;
    let name = people(id);
    let text = match d {
        Free(_) => {
            w.tribes[b].pays_to = None;
            let text = format!("The {} released the {name} from tribute", people(us));
            w.chronicle(ChronicleKind::War, 2, us, text);
            format!("You freed the {name} from tribute")
        }
        Defy(_) => {
            w.stats.tribute.defied += 1;
            tribute::break_free(w, a, id, format!("The {} refused to pay the {name} tribute any longer", people(us)));
            format!("You stopped paying the {name}")
        }
        Submit(_) => {
            crate::submission::submits(w, b, a);
            format!("You agreed to pay the {name} tribute")
        }
        Breach(_) => {
            let tail = letters::breach(w, a, b);
            w.chronicle(ChronicleKind::War, 2, us, format!("The {} renounced their treaty with the {name}{tail}", people(us)));
            format!("You broke the peace with the {name}")
        }
        _ => {
            let talks = &mut w.living.as_mut().unwrap().abroad;
            let marriage = matches!(d, Match(..) | Decline(_, true));
            if o.odds.is_some() { talks.tried.insert((id, marriage), w.month); }
            talks.waiting.retain(|&(p, _)| !matches!(p, Peace(t) if !marriage && t == id) && !matches!(p, Match(t, ..) if marriage && t == id));
            if matches!(d, Decline(..)) { return Ok(format!("You declined the offer from the {name}")); }
            if o.odds.is_some_and(|p| !w.living_rng.gen_bool(p)) { return Ok(format!("The {name} declined your offer. Ask again next year")); }
            if let Match(_, x, y) = d {
                statecraft::join_houses(w, a, b, x, y);
                let left = if w.tribes[b].members.contains(&x) { format!(" and went to live among the {name}") } else { String::new() };
                format!("{} married {}{left}", person(x), person(y))
            } else {
                letters::sign(w, a, b);
                format!("You swore peace with the {name}")
            }
        }
    };
    Ok(text)
}
