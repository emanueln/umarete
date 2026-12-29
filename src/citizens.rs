//! Citizens: those of a town who have a stake in it, the assembly they come to, the officers they
//! choose there, and the wars they will or won't go to.
//!
//! **Who counts.** A free grown-up of the people who lives in a town and has something there to lose,
//! fields of their own or coin put by, counts as a citizen. Nobody is made one: whoever comes to live
//! in a town and gets fields or coin is one, and whoever loses them, or leaves, is one no longer.
//!
//! **The assembly.** Where there are enough citizens, and they are a fair share of the free grown-ups
//! of their people, they come to meet once a year in assembly. It lapses when they have been too few for
//! some years. However the people is ruled, the assembly is there beside the ruler.
//!
//! **Officers.** Each year the assembly chooses two of its ambitious citizens for the year, each
//! citizen backing the one they would sooner see in it (`heirs::liking`), with a little held against
//! whoever has had their year already. Where a host goes out without the ruler, a magistrate who is
//! with it commands it, ahead of anyone the ruler named (`generals`).
//!
//! **War.** Each year the citizens say whether they would go to war: those with fields at stake and
//! nothing to gain hold back; the hungry, the ambitious and a fierce people lean the other way. Where
//! fewer than half would go, their people starts a war the less readily, down to a fifth as readily
//! where none would: a ruler may still go with their own. Once they have said they would, every
//! citizen with a shield or armor of their own goes when a host goes out for land or conquest, by
//! their own means, whether or not they follow whoever leads it.
//!
//! Rolls are on `World::citizens_rng`. `--no-citizens` turns it off.

use crate::culture;
use crate::genes::Trait;
use crate::heirs;
use crate::sim::{Sim, SimId};
use crate::tech::Artifact;
use crate::urban::{self, Tier};
use crate::world::{ChronicleKind, World, people};
use rand::Rng;
use std::collections::BTreeMap;

/// Citizens it takes for an assembly, and the share of the free grown-ups they must be.
const MIN: usize = 25;
const SHARE: f32 = 0.2;
/// Years an assembly goes on meeting with too few.
const LAPSES: u32 = 3;
/// Coin put by that gives someone without fields a stake.
const CENSUS: f32 = 5.0;
/// Magistrates chosen each year, ambition from which a citizen stands, and the most who stand.
const MAGISTRATES: usize = 2;
const STANDS: f32 = 50.0;
const CANDIDATES: usize = 12;
/// What a voter holds against someone for each year they have served already.
const SERVED: f32 = 0.15;
/// How far fields at stake, hunger, ambition and the custom of ferocity lean a citizen to or from war;
/// what they lean to with none of these.
const FIELDS: f32 = 0.3;
const HUNGER: f32 = 0.5;
const AMBITION: f32 = 0.4;
const FEROCITY: f32 = 0.5;
const LEAN: f32 = 0.55;
/// Share of citizens for war at which their people goes to war as readily as without an assembly, and
/// what is left of that readiness where none of them would go: a ruler may still go with their own.
const FOR: f32 = 0.5;
const ANYWAY: f32 = 0.2;
/// Chance that a citizen with arms of their own who is not called otherwise goes with a host.
const DUTY: f64 = 0.75;

/// A people's citizens as of their last assembly.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Body {
    /// Since when they meet, and whether they do now.
    pub since: u32,
    pub sitting: bool,
    /// Years in a row with too few to meet.
    pub short: u32,
    /// Citizens, and the share of them who would go to war.
    pub citizens: u32,
    pub for_war: f32,
    /// This year's magistrates.
    pub magistrates: Vec<SimId>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub bodies: BTreeMap<u32, Body>,
    /// Years each citizen has served as magistrate.
    pub served: BTreeMap<SimId, u32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    /// Assemblies that first met, and that lapsed.
    pub formed: u32,
    pub lapsed: u32,
    /// Assemblies held, and of them those where most would not go to war.
    pub held: u32,
    pub against: u32,
    /// Magistrates chosen, and the hosts they led.
    pub magistrates: u32,
    pub commands: u32,
    /// Citizens who went with a host by their own means.
    pub marched: u32,
}

pub(crate) fn on(world: &World) -> bool {
    world.cfg.citizens && urban::on(world)
}

/// Whether someone of the active tribe counts as a citizen.
fn citizen(world: &World, s: &Sim) -> bool {
    s.alive
        && s.is_adult()
        && !s.is_bound(world.month)
        && urban::tier(world, s.camp) == Tier::Town
        && crate::socii::admitted(world, s.camp)
        && (!s.fields.is_empty() || s.coin >= CENSUS)
}

/// The citizens of the active tribe, in order.
pub(crate) fn roll(world: &World) -> Vec<SimId> {
    let mut v: Vec<SimId> = world.tribe.members.iter().copied().filter(|&m| citizen(world, world.sim(m))).collect();
    v.sort_unstable();
    v
}

/// How far a citizen leans to war, 0 to 1.
fn leans(world: &World, s: &Sim) -> f32 {
    let mut lean = LEAN + FEROCITY * world.tribe.customs[culture::FEROCITY];
    lean += HUNGER * s.starvation.clamp(0.0, 1.0) + AMBITION * (s.t(Trait::Ambition) - 50.0) / 100.0;
    if !s.fields.is_empty() {
        lean -= FIELDS;
    }
    lean.clamp(0.0, 1.0)
}

/// Once a month in the active tribe; the assembly meets once a year.
pub(crate) fn month(world: &mut World) {
    if !on(world) || world.tribe.outcast.is_some() || world.month % 12 != world.tribe.id % 12 {
        return;
    }
    let id = world.tribe.id;
    let citizens = roll(world);
    let enough = enough(world, &citizens);
    let mut body = world.citizens.bodies.get(&id).cloned().unwrap_or_default();
    if !enough {
        if body.sitting {
            body.short += 1;
            if body.short >= LAPSES {
                body = Body::default();
                world.stats.citizens.lapsed += 1;
                world.chronicle(ChronicleKind::Leadership, 2, id, format!("The citizens of the {} were too few to meet any longer", people(id)));
            }
            world.citizens.bodies.insert(id, body);
        }
        return;
    }
    if !body.sitting {
        body = Body { since: world.month, sitting: true, ..Body::default() };
        world.stats.citizens.formed += 1;
        world.chronicle(ChronicleKind::Leadership, 3, id, format!("The citizens of the {} first met in assembly, {} of them", people(id), citizens.len()));
    }
    body.short = 0;
    body.citizens = citizens.len() as u32;
    let ballot = crate::living::ballot(world);
    let for_war = citizens.iter().filter(|&&c| {
        ballot.as_ref().filter(|(id, _)| *id == c).and_then(|(_, b)| b.war).unwrap_or_else(|| leans(world, world.sim(c)) > 0.5)
    }).count();
    body.for_war = for_war as f32 / citizens.len() as f32;
    world.stats.citizens.held += 1;
    world.stats.citizens.against += (body.for_war < FOR) as u32;
    let mut stand = candidates(world, &citizens, ballot.map(|(id, b)| (id, b.stand)));
    draw(&mut world.citizens_rng, &mut stand);
    body.magistrates = choose(world, &citizens, &stand);
    world.stats.citizens.magistrates += body.magistrates.len() as u32;
    for &m in &body.magistrates {
        *world.citizens.served.entry(m).or_insert(0) += 1;
    }
    world.citizens.bodies.insert(id, body);
    if world.month.is_multiple_of(120) {
        world.citizens.served.retain(|&s, _| world.sims[s as usize].alive);
    }
}

fn enough(world: &World, citizens: &[SimId]) -> bool {
    let free = world.tribe.members.iter().filter(|&&m| { let s = world.sim(m); s.alive && s.is_adult() && !s.is_bound(world.month) }).count();
    citizens.len() >= MIN && citizens.len() as f32 >= SHARE * free as f32
}

fn candidates(world: &World, citizens: &[SimId], played: Option<(SimId, bool)>) -> Vec<SimId> {
    citizens.iter().copied().filter(|&c| match played {
        Some((id, stands)) if c == id => stands,
        _ => world.sim(c).t(Trait::Ambition) > STANDS,
    }).collect()
}

fn draw(dice: &mut impl Rng, stand: &mut Vec<SimId>) {
    while stand.len() > CANDIDATES {
        let i = crate::maths::pick(dice, stand.len());
        stand.remove(i);
    }
}

/// With today's roll and today's rivals. Only the drawing of lots can change the result.
pub(crate) fn prospects(world: &World, id: SimId) -> Option<Result<f64, &'static str>> {
    use rand::SeedableRng;
    if !on(world) || !citizen(world, world.sim(id)) { return None; }
    let citizens = roll(world);
    if world.tribe.outcast.is_some() || !enough(world, &citizens) {
        return Some(Err("too few citizens to meet in assembly"));
    }
    let all = candidates(world, &citizens, Some((id, true)));
    let trials = if all.len() > CANDIDATES { 128 } else { 1 };
    let mut dice = rand_chacha::ChaCha8Rng::seed_from_u64(0x4349_5449_5a45_4e53);
    let wins = (0..trials).filter(|_| {
        let mut stand = all.clone();
        draw(&mut dice, &mut stand);
        stand.contains(&id) && choose(world, &citizens, &stand).contains(&id)
    }).count();
    Some(Ok(wins as f64 / trials as f64))
}

/// The citizens choose their magistrates for the year: each backs whoever of those who stand they
/// would sooner see in it, and the most backed are chosen. Nobody puts forward someone whose life is
/// being played (see `living`).
fn choose(world: &World, citizens: &[SimId], stand: &[SimId]) -> Vec<SimId> {
    if stand.is_empty() {
        return Vec::new();
    }
    let mut votes = vec![0u32; stand.len()];
    for &v in citizens {
        let voter = world.sim(v);
        let like = |c: &SimId| heirs::liking(world, voter, world.sim(*c)) - SERVED * world.citizens.served.get(c).copied().unwrap_or(0) as f32;
        let best = (0..stand.len()).max_by(|&a, &b| like(&stand[a]).total_cmp(&like(&stand[b])).then(stand[b].cmp(&stand[a])));
        if let Some(b) = best {
            votes[b] += 1;
        }
    }
    let mut order: Vec<usize> = (0..stand.len()).collect();
    order.sort_by(|&a, &b| votes[b].cmp(&votes[a]).then(stand[a].cmp(&stand[b])));
    order.into_iter().take(MAGISTRATES).map(|i| stand[i]).collect()
}

/// How readily tribe `a` goes to war for what its citizens said at their last assembly.
pub(crate) fn war(world: &World, a: usize) -> f64 {
    if !on(world) {
        return 1.0;
    }
    match world.citizens.bodies.get(&world.tribes[a].id) {
        Some(b) if b.sitting => (ANYWAY + (1.0 - ANYWAY) * (b.for_war / FOR).min(1.0)) as f64,
        _ => 1.0,
    }
}

/// A magistrate of the people of `tribe` with a host, to command it.
pub(crate) fn magistrate(world: &mut World, tribe: u32, side: &[SimId]) -> Option<SimId> {
    if !on(world) {
        return None;
    }
    let body = world.citizens.bodies.get(&tribe).filter(|b| b.sitting)?;
    let m = body.magistrates.iter().copied().find(|m| side.contains(m) && world.sims[*m as usize].alive)?;
    world.stats.citizens.commands += 1;
    Some(m)
}

/// The active tribe musters a host for land or conquest: its citizens with arms of their own go, where
/// they have said they would go to war. Whoever is played doesn't go unasked.
pub(crate) fn muster(world: &mut World, party: &mut Vec<SimId>) {
    if !on(world) {
        return;
    }
    if !world.citizens.bodies.get(&world.tribe.id).is_some_and(|b| b.sitting && b.for_war >= FOR) {
        return;
    }
    for c in roll(world) {
        let s = world.sim(c);
        let armed = s.goods[Artifact::Shield as usize] > 0 || s.goods[Artifact::Armor as usize] > 0 || s.goods[Artifact::BronzeArmor as usize] > 0 || s.goods[Artifact::Mail as usize] > 0;
        if armed && !party.contains(&c) && !crate::living::is(world, c) && world.citizens_rng.gen_bool(DUTY) {
            party.push(c);
            world.stats.citizens.marched += 1;
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Year {
    pub assemblies: u32,
    pub citizens: u32,
    pub marched: u32,
}

pub(crate) const CSV_HEAD: &str = ",assemblies,citizens,citizen_soldiers";

impl Year {
    pub(crate) fn csv(&self) -> String {
        format!(",{},{},{}", self.assemblies, self.citizens, self.marched)
    }
}

pub(crate) fn year(world: &World) -> Year {
    let there = |id: u32| !world.cfg.true_standing || world.tribe.id == id || world.tribe_index(id).is_some();
    let sitting = world.citizens.bodies.iter().filter(|(id, b)| b.sitting && there(**id)).map(|x| x.1);
    let (assemblies, citizens) = sitting.fold((0, 0), |(n, c), b| (n + 1, c + b.citizens));
    Year { assemblies, citizens, marched: world.stats.citizens.marched }
}

pub(crate) fn line(world: &World) -> String {
    let t = &world.stats.citizens;
    let y = year(world);
    format!(
        "Citizens: {} assemblies first met and {} lapsed, {} sitting now with {} citizens; {} assemblies held, at {} of which most would not go to war; {} magistrates chosen, who led {} hosts; {} citizens went to war by their own means",
        t.formed, t.lapsed, y.assemblies, y.citizens, t.held, t.against, t.magistrates, t.commands, t.marched
    )
}

pub(crate) fn fingerprint(world: &World, mut mix: impl FnMut(u32)) {
    for (&t, b) in &world.citizens.bodies {
        [t, b.since, b.sitting as u32, b.short, b.citizens, b.for_war.to_bits()].into_iter().for_each(&mut mix);
        b.magistrates.iter().for_each(|&m| mix(m));
    }
    for (&s, &n) in &world.citizens.served {
        [s, n].into_iter().for_each(&mut mix);
    }
    let draws = world.citizens_rng.get_word_pos();
    (0..128).step_by(32).for_each(|i| mix((draws >> i) as u32));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::farm::Field;
    use crate::world::Config;

    /// One people of `n` grown-ups in one camp that is a town, each with a field; citizens on or off.
    fn town_of(n: u32, on: bool) -> (World, Vec<SimId>) {
        let cfg = Config { grid: 8, founding_tribes: 1, starting_population: n, citizens: on, urbanisation: true, camps: true, ..Config::flat() };
        let mut w = World::new(cfg, 42);
        let mut m = w.tribes[0].members.clone();
        m.sort_unstable();
        w.activate(0);
        let cell = 0;
        w.land.tier[cell] = Tier::Town;
        for &p in &m {
            for t in Trait::ALL {
                w.sim_mut(p).traits.set(t, 50.0);
            }
            let s = w.sim_mut(p);
            (s.age, s.camp, s.starvation, s.coin) = (30 * 12, cell, 0.0, 0.0);
            s.fields = vec![Field { cell, plots: 1, sown: None, growth: 0.0, seed: 1.0, density: 1.0, manure: 0.0, soil: None, titled: false, fallow: 0, sow_again: None, kind: Default::default() }];
        }
        w.month = w.tribe.id % 12;
        (w, m)
    }

    #[test]
    fn the_assemblies_of_peoples_who_are_gone_are_not_counted() {
        let (mut w, _) = town_of(30, true);
        month(&mut w);
        let here = year(&w);
        assert_eq!(here.assemblies, 1);
        w.cfg.true_standing = true;
        let body = w.citizens.bodies.values().next().unwrap().clone();
        w.citizens.bodies.insert(999, body);
        assert_eq!((year(&w).assemblies, year(&w).citizens), (1, here.citizens));
        w.cfg.true_standing = false;
        assert_eq!(year(&w).assemblies, 2);
    }

    #[test]
    fn one_voice_and_one_name_at_the_next_assembly() {
        use crate::{god::Act::*, living::{self, Deed::*}};
        for yes in [true, false] {
            let (mut w, m) = town_of(30, true);
            w.tribe.customs[culture::FEROCITY] = 0.0;
            w.sim_mut(m[0]).starvation = if yes { 0.0 } else { 1.0 };
            w.activate(0);
            living::act(&mut w, Live(Some(m[0]))).unwrap();
            assert_eq!(living::offered(&w, Stand), Some(1.0));
            assert_eq!(living::offered(&w, Vote(yes)), None);
            living::act(&mut w, Do(Stand)).unwrap();
            assert_eq!(living::act(&mut w, Do(Stand)).unwrap_err(), "you are already standing");
            living::act(&mut w, Do(Vote(!yes))).unwrap();
            living::act(&mut w, Do(Vote(yes))).unwrap();
            w.activate(0);
            month(&mut w);
            let b = &w.citizens.bodies[&w.tribe.id];
            assert_eq!(b.magistrates, [m[0]]);
            assert_eq!(b.for_war, yes as u32 as f32 / m.len() as f32);
            w.month += 12;
            month(&mut w);
            let b = &w.citizens.bodies[&w.tribe.id];
            assert!(b.magistrates.is_empty());
            assert_eq!(b.for_war, !yes as u32 as f32 / m.len() as f32);
        }
    }

    #[test]
    fn only_citizens_can_put_their_names_and_votes_in() {
        use crate::{god::Act::*, living::{self, Deed::*}};
        let (mut w, m) = town_of(30, true);
        w.sim_mut(m[0]).fields.clear();
        w.activate(0);
        living::act(&mut w, Live(Some(m[0]))).unwrap();
        for d in [Stand, Vote(true), Vote(false)] {
            assert_eq!(living::act(&mut w, Do(d)).unwrap_err(), "you are not a citizen");
        }
        w.cfg.citizens = false;
        let page = living::shown(&w);
        assert!(!page.contains("do stand") && !page.contains("do vote"));
    }

    #[test]
    fn a_story_keeps_the_vote_and_the_oath_with_the_person_who_gave_them() {
        use crate::{god, living, oaths};
        let play = |story: &str| {
            let (mut w, m) = town_of(30, true);
            w.cfg.oaths = true;
            w.tribe.chief = Some(m[2]);
            w.activate(0);
            god::ordain(&mut w, &god::read(story).unwrap());
            god::between(&mut w);
            assert!(w.god.deeds.iter().all(|d| d.refused.is_none()));
            w.activate(0);
            month(&mut w);
            w.tribe.chief = Some(m[3]);
            oaths::seated(&mut w, m[3]);
            w.activate(0);
            living::month(&mut w);
            w
        };
        let story = "m0 live 0\nm0 do swear\nm0 do refuse oath\nm0 do vote no\nm0 do vote yes\nm0 do stand";
        let w = play(story);
        let saved: String = w.god.commands().iter().map(|c| format!("{c}\n")).collect();
        let again = play(&saved);
        assert_eq!(w.fingerprint(), again.fingerprint());
        assert_eq!(living::shown(&w), living::shown(&again));
        let other = play(&format!("{story}\nm0 live 1"));
        assert!(other.citizens.bodies[&other.tribes[0].id].magistrates.is_empty());
    }

    #[test]
    fn the_odds_include_the_drawing_of_lots() {
        use crate::living::{self, Deed::Stand};
        let (mut w, m) = town_of(30, true);
        for &c in &m { w.sim_mut(c).traits.set(Trait::Ambition, 80.0); }
        // The others have served so often that this newcomer wins whenever drawn.
        for &c in &m[1..] { w.citizens.served.insert(c, 40); }
        let dice = w.citizens_rng.clone();
        w.activate(0);
        living::act(&mut w, crate::god::Act::Live(Some(m[0]))).unwrap();
        let odds = living::offered(&w, Stand).unwrap();
        assert_eq!(dice, w.citizens_rng);
        let served = w.citizens.served.clone();
        let mut wins = 0;
        for _ in 0..500 {
            living::act(&mut w, crate::god::Act::Do(Stand)).unwrap();
            w.activate(0);
            month(&mut w);
            wins += w.citizens.bodies[&w.tribe.id].magistrates.contains(&m[0]) as u32;
            w.citizens.served.clone_from(&served);
            w.activate(0);
        }
        assert!(odds > 0.0 && odds < 1.0);
        assert!((odds - wins as f64 / 500.0).abs() < 0.09);
    }

    #[test]
    fn a_town_of_citizens_meets_and_chooses_two_and_nobody_when_off() {
        let (mut w, m) = town_of(40, true);
        for &p in &m[..5] {
            w.sim_mut(p).traits.set(Trait::Ambition, 80.0);
        }
        month(&mut w);
        let b = &w.citizens.bodies[&w.tribe.id];
        assert!(b.sitting);
        assert_eq!(b.citizens, 40);
        assert_eq!(b.magistrates.len(), 2);
        assert!(b.magistrates.iter().all(|x| m[..5].contains(x)), "only the ambitious stand");
        assert_eq!(w.stats.citizens.formed, 1);
        let (mut off, _) = town_of(40, false);
        month(&mut off);
        assert!(off.citizens.bodies.is_empty());
        assert_eq!(off.citizens_rng.get_word_pos(), 0);
    }

    #[test]
    fn without_a_stake_or_a_town_nobody_is_a_citizen() {
        let (mut w, m) = town_of(40, true);
        for &p in &m {
            w.sim_mut(p).fields.clear();
        }
        month(&mut w);
        assert!(w.citizens.bodies.is_empty(), "no fields and no coin");
        for &p in &m {
            w.sim_mut(p).coin = CENSUS;
        }
        month(&mut w);
        assert!(w.citizens.bodies[&w.tribe.id].sitting, "coin will do");
        let cell = w.sim(m[0]).camp;
        w.land.tier[cell] = Tier::Village;
        assert!(roll(&w).is_empty());
    }

    #[test]
    fn farmers_with_nothing_to_gain_hold_their_people_back_from_war() {
        let (mut w, m) = town_of(40, true);
        w.tribe.customs[culture::FEROCITY] = 0.2;
        month(&mut w);
        let id = w.tribe.id;
        w.activate(0);
        assert!(war(&w, 0) < 1.0, "{}", w.citizens.bodies[&id].for_war);
        w.activate(0);
        for &p in &m {
            w.sim_mut(p).starvation = 1.0;
        }
        w.month += 12;
        month(&mut w);
        w.activate(0);
        assert_eq!(war(&w, 0), 1.0, "the hungry would go");
    }

    #[test]
    fn the_armed_go_when_their_citizens_would_go_to_war() {
        let (mut w, m) = town_of(40, true);
        for &p in &m {
            w.sim_mut(p).starvation = 1.0;
        }
        for &p in &m[..10] {
            w.sim_mut(p).goods[Artifact::Shield as usize] = 1;
        }
        month(&mut w);
        let mut party = vec![m[20]];
        muster(&mut w, &mut party);
        assert!(party.len() > 3 && party.len() <= 11, "{}", party.len());
        assert!(party[1..].iter().all(|p| m[..10].contains(p)));
    }

    #[test]
    fn someone_whose_life_is_played_neither_stands_nor_marches_unasked() {
        for lived in [false, true] {
            let (mut w, m) = town_of(40, true);
            if lived {
                w.activate(0);
                crate::living::act(&mut w, crate::god::Act::Live(Some(m[0]))).unwrap();
                w.activate(0);
            }
            for &p in &m {
                w.sim_mut(p).starvation = 1.0;
            }
            w.sim_mut(m[0]).traits.set(Trait::Ambition, 80.0);
            w.sim_mut(m[0]).goods[Artifact::Shield as usize] = 1;
            month(&mut w);
            assert_eq!(w.citizens.bodies[&w.tribe.id].magistrates.contains(&m[0]), !lived);
            let went = (0..40).any(|_| {
                let mut party = vec![m[20]];
                muster(&mut w, &mut party);
                party.contains(&m[0])
            });
            assert_eq!(went, !lived);
        }
    }
}
