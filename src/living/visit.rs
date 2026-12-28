//! A visit takes a share of the month. Home, and the hands and mouths
//! reckoned there, stay where they were.
use super::*;

/// Whose camp it is. Outcasts can sit on land others hold, so look first for a people with somebody there.
pub(super) fn host(w: &World, c: usize) -> Option<usize> {
    let mut all = w.tribes.iter().enumerate().filter(|(_, t)| t.cells.contains(&c)).map(|(i, _)| i);
    all.clone().find(|&i| w.tribe_population(&w.tribes[i]).any(|p| p.alive && p.is_born() && p.camp == c)).or_else(|| all.next())
}

pub(super) fn called(t: &crate::world::Tribe) -> &str {
    if t.outcast.is_some() { "outcasts" } else { &t.name }
}

// A day's walk for a step on level ground. The way back can cost more.
fn walk(w: &World, from: usize, to: usize) -> Option<(usize, u8)> {
    if from == to { return None; }
    let (path, out) = trade::route(w, from, to, 0.0, false)?;
    let (_, back) = trade::route(w, to, from, 0.0, false)?;
    let side = w.land.side_between(from, path[1]).unwrap_or_else(|| {
        if path[1] == from + 1 { 1 } else if path[1] + 1 == from { 4 } else if path[1] > from { 2 } else { 5 }
    });
    Some((side, (out.ceil().max(1.0) + back.ceil().max(1.0)) as u8))
}

pub(super) fn days(w: &World, d: Deed) -> u8 {
    if let Visit(c) = d {
        w.living.as_ref().and_then(|l| walk(w, w.sim(l.who).camp, c)).map_or(0, |(_, n)| n)
    } else { d.days() }
}

fn dangerous(w: &World, t: usize, b: usize) -> bool {
    let (a, b) = (w.tribes[t].id, w.tribes[b].id);
    a != b && (w.relation(a, b) <= -0.5 || w.ravages.opposed(a, b, w.month) || w.sieges.iter().any(|s| (s.by, s.on) == (a, b) || (s.by, s.on) == (b, a)))
}

pub(super) fn offer(w: &World, t: usize, s: &Sim, c: usize) -> Result<Offer, String> {
    require(w.cfg.camps && s.camp != c, "choose another camp")?;
    require(!crate::kidnap::held(w, s.id) && s.bond.is_none(), "you are not free to go")?;
    require(s.sick.is_none() && s.ill_until <= w.month && s.beaten_until <= w.month && s.resting.is_none(), "you must rest at home")?;
    let b = host(w, c).ok_or("nobody lives there")?;
    require(w.tribe_population(&w.tribes[b]).any(|p| p.alive && p.is_born() && p.camp == c), "nobody lives there")?;
    require(walk(w, s.camp, c).is_some(), "there is no way there on foot")?;
    let mut says = "The days count the walk there and back.".to_string();
    if dangerous(w, t, b) { says += " It is dangerous there. Someone may attack you and you may die."; }
    Ok(Offer { says, ..Offer::default() })
}

pub(super) fn arrive(w: &mut World, t: usize, id: SimId, c: usize) -> String {
    let b = host(w, c).unwrap();
    w.living.as_mut().unwrap().away = Some(c);
    if dangerous(w, t, b) && w.cfg.crime {
        let foe = w.tribe_population(&w.tribes[b]).filter(|s| s.camp == c && s.alive && s.is_adult() && !s.sits_out && !s.is_bound(w.month))
            .max_by_key(|s| (bears(s, id), s.t(Trait::Ambition) as i32, s.id)).map(|s| s.id);
        if let Some(x) = foe && violence::waylaid(w, x, id) {
            return format!("{} set upon you on the way in", person(x));
        }
    }
    format!("You went to visit the {}", people(w.tribes[b].id))
}

pub(super) fn roads(w: &World, l: &Living, s: &Sim) -> String {
    if !w.cfg.camps { return "[]".into(); }
    let from = l.away.unwrap_or(s.camp);
    let mut camps = BTreeMap::new();
    for (i, tribe) in w.tribes.iter().enumerate() {
        for p in w.tribe_population(tribe).filter(|p| p.alive && p.is_born() && p.camp < w.land.len() && p.camp != from) {
            if l.away.is_some() && p.camp != s.camp { continue; }
            if tribe.cells.contains(&p.camp) { *camps.entry((p.camp, i)).or_insert(0) += 1; }
        }
    }
    let mut roads = Vec::new();
    for ((c, i), count) in camps {
        if host(w, c) != Some(i) { continue; }
        if let Some((side, days)) = walk(w, from, c) {
            roads.push((days, camp::distance(w, from, c), c, i, count, side));
        }
    }
    roads.sort_unstable();
    list(roads.into_iter().take(12), |(_, _, c, i, count, side)| {
        let tribe = &w.tribes[i];
        let deed = if l.away.is_some() { Return } else { Visit(c) };
        format!(r#"{{"cell":{c},"side":{side},"place":{},"people":{},"ours":{},"count":{count},"offer":{}}}"#,
            or_null(crate::starts::place(w, c).map(text)), text(called(tribe)), tribe.members.contains(&s.id), super::one_offer(w, deed))
    })
}
