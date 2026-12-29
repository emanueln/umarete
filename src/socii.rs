//! A province can send people in place of grain. A ruler with full barns and enemies
//! near at hand may be glad of the bargain, especially where little of what the
//! governor takes ever comes down the road to the seat.
//!
//! When the host sets out for land the governor calls on those still at home.
//! The province remembers all who went, however they came to be in the host.
//! It is one thing to lose their work for a season and another to bury them.

use crate::genes::Trait;
use crate::realms::Province;
use crate::sim::SimId;
use crate::world::{Tribe, World};
use crate::{culture, household, living, realms, specialists};
use rand::Rng;
use std::collections::BTreeSet;

#[derive(Clone, Debug, Default)]
pub(crate) struct Service {
    pub soldiers: bool,
    review: u32,
    pub burden: f32,
    years: u32,
    last: Option<u32>,
    sent: u32,
    fallen: u32,
}

impl Service {
    pub(crate) fn shown(&self) -> String {
        format!("[{},{},{},{}]", self.soldiers, self.years, self.sent, self.fallen)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Tally {
    pub bargains: u32,
    pub called: u32,
    pub sent: u32,
    pub fallen: u32,
}

pub(crate) fn on(w: &World) -> bool {
    w.cfg.realms && w.cfg.soldier_dues
}

fn able(w: &World, t: &Tribe, id: SimId) -> f32 {
    let s = w.sim(id);
    if s.alive && s.is_adult() && specialists::goes_to_war(s) && !living::is(w, id) {
        culture::fights(s, t.customs[culture::DIVISION])
    } else {
        0.0
    }
}

/// The strongest ill-disposed neighbour against whoever could hold the seat without this province.
fn need(w: &World, p: &Province) -> f32 {
    let t = &w.tribe;
    let home = t.members.iter().filter(|&&id| !p.cells.contains(&w.sim(id).camp)).map(|&id| able(w, t, id)).sum::<f32>();
    let danger = w.neighbouring_tribes(&t.cells, t.id).into_iter().filter_map(|id| w.tribe_index(id).map(|i| &w.tribes[i]))
        .map(|other| (-w.relation(t.id, other.id)).max(0.0) * other.members.iter().map(|&id| able(w, other, id)).sum::<f32>())
        .fold(0.0, f32::max);
    let war = w.month < t.realm.beaten_until || w.sieges.iter().any(|s| s.on == t.id || s.by == t.id);
    (danger / (home + 1.0) + 4.0 / (home + 4.0) + war as u8 as f32).min(2.0)
}

fn turnout(w: &World, p: &Province, g: SimId, word: f32) -> f32 {
    0.65 * word * (0.4 + 0.006 * w.sim(g).t(Trait::Loyalty)) * (1.0 - p.grievance.clamp(0.0, 1.0))
}

pub(crate) fn terms(w: &mut World, p: &mut Province, locals: &[SimId], g: SimId, word: f32, near: bool) -> bool {
    if !w.cfg.soldier_dues { return false; }
    let Some(c) = w.tribe.chief else { return p.service.soldiers };
    if near || living::is(w, c) || w.month < p.service.review { return p.service.soldiers; }
    let ruler = w.sim(c);
    let hearth = w.sim(household::owner(w, c));
    let rate = 0.18 * crate::statecraft::dues(w) * (1.5 - ruler.t(Trait::Generosity) / 100.0);
    let kept = 0.5 * (1.0 - w.sim(g).t(Trait::Generosity) / 100.0);
    let food = locals.iter().copied().filter(|&id| id != c && id != g && !crate::temple_politics::exempt(w, id) && !crate::alliances::exempt(w, id))
        .map(|id| (w.sim(id).store - 2.0).max(0.0) * (1.0 - kept) + (w.sim(id).grain - 2.0).max(0.0)).sum::<f32>();
    let arrives = food * rate * crate::honors::arrives(w, word);
    let value = arrives / (1.0 + (hearth.store + hearth.grain).max(0.0) / 12.0);
    let hands = locals.iter().map(|&id| able(w, &w.tribe, id)).sum::<f32>();
    let worth = hands * turnout(w, p, g, word) * (0.1 + ruler.t(Trait::Ambition) / 100.0 + need(w, p));
    // A change must be worth the trouble. Give the governor five harvests on the new terms.
    let soldiers = if p.service.soldiers { worth * 1.5 >= value } else { worth > value * 1.5 && worth >= 1.0 };
    if soldiers != p.service.soldiers {
        p.service.review = w.month + 60;
        p.service.soldiers = soldiers;
        w.stats.socii.bargains += soldiers as u32;
    }
    soldiers
}

pub(crate) struct Company {
    province: usize,
    hands: f32,
    away: Vec<(SimId, f32)>,
}

fn goods(w: &World, id: SimId) -> f32 {
    let s = w.sim(id);
    s.store + s.grain
}

pub(crate) fn muster(w: &mut World, a: usize, party: &mut Vec<SimId>, setting_out: bool) -> Vec<Company> {
    let t = &w.tribes[a];
    if !on(w) || t.realm.provinces.is_empty() { return Vec::new(); }
    let mut going: BTreeSet<_> = party.iter().copied().collect();
    let mut companies = Vec::new();
    for (province, p) in t.realm.provinces.iter().enumerate() {
        if !p.service.soldiers { continue; }
        let call = p.governor.filter(|&g| setting_out && w.sim(g).alive && !living::is(w, g))
            .map_or(0.0, |g| turnout(w, p, g, realms::word(t, w.sim(g).camp)));
        let mut hands = 0.0;
        let mut away = Vec::new();
        for &id in &t.members {
            if !p.cells.contains(&w.sim(id).camp) { continue; }
            let ready = able(w, t, id);
            hands += ready;
            if !going.contains(&id) && call * ready > 0.0 && !crate::levies::out(w, id) && w.socii_rng.gen_bool((call * ready) as f64) {
                going.insert(id);
                party.push(id);
                w.stats.socii.called += 1;
            }
            if going.contains(&id) { away.push((id, goods(w, id))); }
        }
        if !away.is_empty() { companies.push(Company { province, hands, away }); }
    }
    companies
}

pub(crate) fn returned(w: &mut World, a: usize, companies: Vec<Company>) {
    for Company { province, hands, away } in companies {
        let sent = away.len() as u32;
        let fallen = away.iter().filter(|&&(id, _)| !w.sim(id).alive).count() as u32;
        let spoils = away.iter().filter(|&&(id, _)| w.sim(id).alive).map(|&(id, before)| (goods(w, id) - before).clamp(0.0, 2.0)).sum::<f32>();
        let s = &mut w.tribes[a].realm.provinces[province].service;
        let year = w.month / 12;
        s.years += (s.last != Some(year)) as u32;
        s.last = Some(year);
        s.sent += sent;
        s.fallen += fallen;
        s.burden += (0.4 * sent as f32 + 3.0 * fallen as f32 - 0.2 * spoils) / hands.max(1.0);
        w.stats.socii.sent += sent;
        w.stats.socii.fallen += fallen;
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Year {
    provinces: u32,
    tally: Tally,
}

pub(crate) const CSV_HEAD: &str = ",soldier_provinces,soldier_bargains,provincial_calls,provincial_marches,provincial_fallen";

impl Year {
    pub(crate) fn csv(&self) -> String {
        let t = self.tally;
        format!(",{},{},{},{},{}", self.provinces, t.bargains, t.called, t.sent, t.fallen)
    }
}

pub(crate) fn year(w: &World) -> Year {
    let provinces = w.tribes.iter().flat_map(|t| &t.realm.provinces).filter(|p| p.service.soldiers).count() as u32;
    Year { provinces, tally: w.stats.socii }
}

pub(crate) fn report(worlds: &[World]) {
    if worlds.iter().any(on) {
        let sum = |f: fn(Tally) -> u32| worlds.iter().map(|w| f(w.stats.socii)).sum::<u32>();
        println!("Provinces took on soldier dues {} times. Provincials marched {} times, {} called by governors, and {} fell.",
            sum(|t| t.bargains), sum(|t| t.sent), sum(|t| t.called), sum(|t| t.fallen));
    }
}

pub(crate) fn fingerprint(w: &World, mut mix: impl FnMut(u32)) {
    let t = w.stats.socii;
    [t.bargains, t.called, t.sent, t.fallen].into_iter().for_each(&mut mix);
    for p in w.tribes.iter().flat_map(|t| &t.realm.provinces) {
        let s = &p.service;
        [s.soldiers as u32, s.review, s.burden.to_bits(), s.years, s.last.unwrap_or(u32::MAX), s.sent, s.fallen].into_iter().for_each(&mut mix);
    }
    let draws = w.socii_rng.get_word_pos();
    (0..128).step_by(32).for_each(|i| mix((draws >> i) as u32));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn realm() -> World {
        let mut w = crate::satraps::tests::realm();
        w.cfg.soldier_dues = true;
        w.cfg.tech_eras = false;
        w.tribes[0].customs[culture::DIVISION] = 0.0;
        let p = &mut w.tribes[0].realm.provinces[0];
        p.grievance = 0.0;
        p.service.soldiers = true;
        p.service.review = 60;
        let g = p.governor.unwrap();
        w.sim_mut(g).traits.set(Trait::Loyalty, 100.0);
        w
    }

    #[test]
    fn a_hungry_ruler_wants_the_food_if_there_is_any() {
        let mut w = realm();
        w.activate(0);
        let mut p = w.tribe.realm.provinces.pop().unwrap();
        let g = p.governor.unwrap();
        let c = w.tribe.chief.unwrap();
        let locals: Vec<_> = w.tribe.members.iter().copied().filter(|&id| w.sim(id).camp == 8).collect();
        w.sim_mut(c).store = 0.0;
        for &id in &locals { w.sim_mut(id).store = 100.0; }
        w.month = 60;
        assert!(!terms(&mut w, &mut p, &locals, g, 1.0, false));
        for &id in &locals { w.sim_mut(id).store = 0.0; }
        w.tribe.realm.beaten_until = 180;
        assert!(!terms(&mut w, &mut p, &locals, g, 1.0, false));
        w.month = 120;
        assert!(terms(&mut w, &mut p, &locals, g, 1.0, false));
    }

    #[test]
    fn neither_collector_nor_grain_ship_comes() {
        let mut w = realm();
        for id in w.tribes[0].members.clone() {
            w.sim_mut(id).store = if w.sim(id).camp == 8 { 30.0 } else { 0.0 };
        }
        w.month = 5;
        crate::satraps::month(&mut w);
        assert_eq!(w.stats.satraps.shipments, 0);
        w.activate(0);
        let mut p = w.tribe.realm.provinces.pop().unwrap();
        realms::unrest(&mut w, &mut p, &[]);
        assert!(w.tribe.members.iter().all(|&id| w.sim(id).camp != 8 || w.sim(id).store == 30.0));
    }

    #[test]
    fn nobody_goes_twice_or_is_sent_unasked() {
        let mut w = realm();
        let locals: Vec<_> = w.tribes[0].members.iter().copied().filter(|&id| w.sim(id).camp == 8).collect();
        let played = locals[1];
        living::act(&mut w, crate::god::Act::Live(Some(played))).unwrap();
        let mut party = vec![locals[0]];
        let sent = muster(&mut w, 0, &mut party, true);
        assert!(party.len() > 1 && !party.contains(&played));
        assert_eq!(party.len(), party.iter().collect::<BTreeSet<_>>().len());
        assert_eq!(sent[0].away.len(), party.len());
        w.cfg.soldier_dues = false;
        let before = w.socii_rng.get_word_pos();
        assert!(muster(&mut w, 0, &mut party, true).is_empty());
        assert_eq!(before, w.socii_rng.get_word_pos());
    }

    #[test]
    fn the_fallen_are_missed() {
        let anger = |dead: bool| {
            let mut w = realm();
            let id = w.tribes[0].realm.provinces[0].governor.unwrap();
            let sent = muster(&mut w, 0, &mut vec![id], true);
            let fighter = sent[0].away.iter().find(|x| x.0 != id).unwrap().0;
            w.sim_mut(fighter).alive = !dead;
            returned(&mut w, 0, sent);
            w.sim_mut(fighter).alive = true;
            w.activate(0);
            let mut p = w.tribe.realm.provinces.pop().unwrap();
            realms::unrest(&mut w, &mut p, &[]);
            p.grievance
        };
        assert!(anger(true) > anger(false));
    }
}
