//! What a king has that a chief hasn't, and what no ruler has for long: a people
//! that is mostly against them.
//!
//! A chief is listened to. A king has officers, storehouses and a court where
//! quarrels end, and one who holds a crown may think of handing on more than they
//! were given. So a king's word carries further and more far places can be minded
//! at once. It takes a good many people before anyone needs that, and few will bow
//! to somebody they grew up with.
//!
//! Those who have had enough of a ruler leave, if they are few. If they are most of
//! the people there is no reason why they should be the ones to go. They stay, and
//! turn the ruler out, with whoever still stands by them.

use crate::breakaway::Way;
use crate::social::{self, Factions};
use crate::statecraft::Regime;
use crate::world::{ChronicleKind, Tribe, World, people, person};
use crate::civil;
use crate::guards;
use crate::politics;

/// What each kind of ruler has to rule with, next to what the age gives.
const KING: f32 = 1.6;
const PRIESTS: f32 = 1.0;
const SHARED: f32 = 0.85;
/// Grown people from which there begins to be need of a king, how many more until
/// there is every need, and what that says for one. Fewer speak as much against it.
const ENOUGH: f32 = 80.0;
const MANY: f32 = 240.0;
const NEED: f32 = 0.3;
/// How much likelier a king is to want somebody else's land than a chief as strong.
const CLAIMS: f32 = 1.4;
/// Share of the grown people who have to be against a ruler to turn them out, and
/// how many must stand by the ruler to go off as a people of their own.
const MOST: f32 = 0.5;
const STAND_BY: usize = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    /// Rulers turned out by most of their people, and those who left with a following.
    pub turned_out: u32,
    pub went_with: u32,
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.crowns
}

pub(crate) fn officers(world: &World, t: &Tribe) -> f32 {
    if !on(world) {
        return 1.0;
    }
    match t.state.regime {
        Regime::Kingship => KING,
        Regime::Chiefs | Regime::Temple => PRIESTS,
        Regime::Council | Regime::Merchants | Regime::League => SHARED,
    }
}

/// How much the size of the active tribe speaks for a kingship.
pub(crate) fn need(world: &World, grown: usize) -> f32 {
    if on(world) { NEED * ((grown as f32 - ENOUGH) / MANY).clamp(-0.5, 1.0) } else { 0.0 }
}

pub(crate) fn claims(world: &World, t: &Tribe) -> f32 {
    if on(world) && t.state.regime == Regime::Kingship { CLAIMS } else { 1.0 }
}

/// Whether those about to leave the active tribe are most of it. Then they stay,
/// and the ruler will hear from them (see `risings`).
pub(crate) fn sooner_stay(world: &mut World, f: &Factions, leaders: &[usize]) -> bool {
    let Some(chief) = world.tribe.chief.filter(|&c| on(world) && world.sim(c).alive && world.tribe.outcast.is_none()) else { return false };
    let (leave, stay) = social::split_adult_counts(world, f, leaders);
    let head = f.adults[leaders[0]];
    if head == chief || leave as f32 <= crate::legitimacy::most(world, MOST) * (leave + stay) as f32 {
        return false;
    }
    // Whoever swore to the ruler may keep their word and go instead.
    if crate::oaths::goes_instead(world, head) {
        if !world.cfg.kept_oaths || crate::living::is(world, head) {
            return false;
        }
        // It is their word and nobody else's. They go by themselves, and the rest are left with nobody to speak
        // for them.
        world.exiles.push((head, world.tribe.id));
        return true;
    }
    world.tribe.risen = Some((head, leave as u32));
    world.tribe.raised_by = if world.cfg.kingmakers { leaders[1..].iter().map(|&i| f.adults[i]).collect() } else { Vec::new() };
    true
}

/// Once the month's quarrels are over: whoever had most of the people behind them
/// takes the seat, and the last ruler goes with those who will still have them.
pub(crate) fn risings(world: &mut World) {
    let Some((head, behind)) = world.tribe.risen.take() else { return };
    let raised_by = std::mem::take(&mut world.tribe.raised_by);
    let Some(old) = world.tribe.chief.filter(|&c| c != head && world.sim(c).alive) else { return };
    let was = world.tribe.state.regime;
    let s = world.sim(head);
    if !s.alive || !s.is_adult() || s.is_bound(world.month) || !world.tribe.members.contains(&head) {
        return;
    }
    // Whoever still has people to fight with may do that (see `civil`).
    if civil::stands_firm(world, old, head) {
        return;
    }
    let dead = civil::puts_to_death(world, head, old, true);
    politics::end_reign(world);
    politics::install_chief(world, head);
    // They would have followed them to another country, and follow them now. Later they may think better of it.
    for id in raised_by {
        let s = world.sim(id);
        if s.alive && s.patron.is_none() && id != old && id != head && world.tribe.members.contains(&id) && !crate::living::is(world, id) {
            social::change_patron(world, id, Some(head));
        }
    }
    let id = world.tribe.id;
    let f = Factions::build(world);
    let (mut gone, mut fights) = (false, false);
    if let Some(i) = f.pos_of(old) {
        let (leave, stay) = social::split_adult_counts(world, &f, &[i]);
        gone = leave >= STAND_BY && stay >= STAND_BY && leave < stay;
        // Whoever has the seat now may not let them.
        let way = if gone { crate::breakaway::way_out(world, &f, &[i]) } else { Way::Open };
        gone &= way == Way::Open;
        fights = way == Way::War;
        if gone {
            social::split(world, &f, &[i]);
        }
    }
    f.release(world);
    world.stats.crowns.turned_out += 1;
    let fled = !gone && !fights && guards::leaves(world, old, head);
    world.stats.crowns.went_with += gone as u32;
    let end = if dead { "who paid for it with their life" } else if gone { "who left with those who still stood by them" } else if fights { "who took up arms with those who still stood by them" } else if fled { "who went into exile sooner than live among them" } else { "who had to live among them like anybody else" };
    let text = format!("Most of the {}, {behind} grown people, stood behind {} and would not go on under {}, {end}", people(id), person(head), person(old));
    world.chronicle(ChronicleKind::Leadership, 3, id, text);
    // The houses have their say once the dust has settled (see `polities::houses_rise`).
    if was == Regime::Kingship && crate::polities::on(world) {
        world.tribe.ended = Some(was);
    }
}

pub(crate) fn line(world: &World) -> String {
    let t = &world.stats.crowns;
    let kings = world.landed().filter(|t| t.state.regime == Regime::Kingship);
    let (mut n, mut land) = (0, 0);
    for t in kings {
        n += 1;
        land += t.cells.len();
    }
    format!("Crowns: {n} kingdoms now with {land} parcels between them; {} rulers turned out by most of their people, {} of whom left with a following", t.turned_out, t.went_with)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::realms;
    use crate::sim::SimId;
    use crate::world::Config;

    /// A people under one chief, with this many of 40 following somebody else.
    fn world(against: usize) -> (World, Vec<SimId>) {
        let cfg = Config { founding_tribes: 1, starting_population: 40, breakups: true, crowns: true, ..Config::bare() };
        let mut w = World::new(cfg, 4);
        for s in &mut w.sims {
            (s.partner, s.patron, s.age, s.mother, s.father) = (None, None, 400, None, None);
            (s.wives, s.children) = (Vec::new(), Vec::new());
        }
        let m = w.tribes[0].members.clone();
        w.tribes[0].chief = Some(m[0]);
        for (k, &id) in m.iter().enumerate().skip(2) {
            w.sim_mut(id).patron = Some(if k < against + 1 { m[1] } else { m[0] });
        }
        w.activate(0);
        (w, m)
    }

    #[test]
    fn a_few_leave_and_most_take_the_seat() {
        let (mut w, m) = world(12);
        let f = Factions::build(&mut w);
        let at = f.pos_of(m[1]).unwrap();
        assert!(!sooner_stay(&mut w, &f, &[at]) && w.tribe.risen.is_none());
        f.release(&mut w);

        let (mut w, m) = world(28);
        let f = Factions::build(&mut w);
        let at = f.pos_of(m[1]).unwrap();
        assert!(sooner_stay(&mut w, &f, &[at]));
        f.release(&mut w);
        risings(&mut w);
        assert_eq!(w.tribe.chief, Some(m[1]));
        assert_eq!((w.tribe.members.len(), w.new_tribes.len()), (28, 1));
        assert!(w.new_tribes[0].members.contains(&m[0]));
        assert_eq!(w.stats.crowns, Tally { turned_out: 1, went_with: 1 });
    }

    #[test]
    fn whoever_raised_a_ruler_follows_them() {
        for on in [false, true] {
            let (mut w, m) = world(14);
            w.cfg.kingmakers = on;
            // Another 14 have a head of their own.
            for &id in &m[16..29] {
                w.sim_mut(id).patron = Some(m[15]);
            }
            w.sim_mut(m[15]).patron = None;
            let f = Factions::build(&mut w);
            let going = [f.pos_of(m[1]).unwrap(), f.pos_of(m[15]).unwrap()];
            assert!(sooner_stay(&mut w, &f, &going));
            f.release(&mut w);
            risings(&mut w);
            assert_eq!(w.tribe.chief, Some(m[1]));
            assert_eq!(w.sim(m[15]).patron, on.then_some(m[1]));
        }
    }

    #[test]
    fn an_oath_takes_nobody_along_but_whoever_swore_it() {
        for kept in [false, true] {
            let (mut w, m) = world(28);
            (w.cfg.oaths, w.cfg.kept_oaths) = (true, kept);
            w.sim_mut(m[1]).traits.set(crate::genes::Trait::Loyalty, 100.0);
            w.sim_mut(m[1]).norms[crate::culture::FAITH] = 1.0;
            w.oaths.sworn.insert(m[1], (m[0], 0));
            // Oaths hold them most of the time.
            let mut held = false;
            for seed in 0..20 {
                w.oaths_rng = rand::SeedableRng::seed_from_u64(seed);
                (w.tribe.risen, w.exiles) = (None, Vec::new());
                let f = Factions::build(&mut w);
                let at = f.pos_of(m[1]).unwrap();
                let stay = sooner_stay(&mut w, &f, &[at]);
                f.release(&mut w);
                assert!(stay || !kept, "most of a people stay");
                if kept && w.exiles == [(m[1], w.tribe.id)] {
                    held = true;
                    assert!(w.tribe.risen.is_none());
                }
                held |= !kept && !stay;
            }
            assert!(held);
        }
    }

    #[test]
    fn whoever_goes_into_exile_does_not_live_among_them() {
        let (mut fled, mut stayed) = (0, 0);
        for seed in 0..30 {
            let (mut w, m) = world(39);
            w.cfg.guards = true;
            w.guards_rng = rand::SeedableRng::seed_from_u64(seed);
            w.tribe.risen = Some((m[1], 39));
            risings(&mut w);
            let exiled = !w.exiles.is_empty();
            let told = |what: &str| w.chronicle.iter().filter(|e| e.text.contains(what)).count();
            assert_eq!((told("into exile"), told("had to live among them")), (exiled as usize, !exiled as usize));
            (fled, stayed) = (fled + exiled as u32, stayed + !exiled as u32);
        }
        assert!(fled > 0 && stayed > 0, "{fled} {stayed}");
    }

    #[test]
    fn a_king_has_more_to_rule_with_and_many_need_one() {
        let (mut w, _) = world(5);
        let chief = realms::means(&w, &w.tribe);
        w.tribe.state.regime = Regime::Kingship;
        assert!(realms::means(&w, &w.tribe) > chief && claims(&w, &w.tribe) > 1.0);
        assert!(need(&w, 40) < 0.0 && need(&w, 400) > 0.2);
        w.cfg.crowns = false;
        assert_eq!((realms::means(&w, &w.tribe), need(&w, 400)), (chief, 0.0));
    }
}
