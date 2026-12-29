//! Heirs: everyone who matters has someone they would like to see lead next.
//!
//! When a chief dies, the leaders of the tribe line up behind their favourites:
//! themselves, kin, their own people, the generous and the renowned, with a
//! say for the dead chief's wish and for the tribe's custom. Those with the
//! least backing drop out and their backers turn to their next choice, until
//! one is left. The month after, whoever is stuck with a chief they like much
//! less than their favourite may leave, taking their following along and
//! drawing in others, from any network, who feel the same.

use crate::breakaway::Way;
use crate::reputation;
use crate::letters;
use crate::belief;
use crate::culture;
use crate::genes::Trait;
use crate::guilds;
use crate::marriage;
use crate::nobility;
use crate::politics::{self, ElectionMethod};
use crate::sim::{Sim, SimId};
use crate::social::{self, Factions};
use crate::tongue;
use crate::warbands;
use crate::world::{ChronicleKind, World, people, person};
use rand::Rng;

/// Ambition above which a leader puts themselves forward.
const AMBITION: f32 = 50.0;
/// What custom adds for the heir it calls for.
const CUSTOM: f32 = 0.5;
/// What the dead chief's wish adds, for the fully loyal among their people.
const WISH: f32 = 0.4;
/// How much the sworn would like to see their captain lead, and what cohesion
/// adds; and what a captain's renown adds for anyone, where war counts for most.
const CAPTAIN: f32 = 0.3;
const CAPTAIN_TOGETHER: f32 = 0.5;
const MARTIAL: f32 = 0.3;
/// Age, in months, at which custom honours an elder in full.
const ELDER_AGE: f32 = 60.0 * 12.0;
/// How readily the disappointed leave.
const LEAVE: f32 = 1.0;
/// How readily others who feel the same go along with them.
const FOLLOW: f32 = 1.0;
/// Adults needed on each side when a tribe breaks over its new chief: about 30
/// people. Fewer would rather put up with a poor chief than live alone.
const MIN_SIDE: usize = 12;

/// The leaders whose backing counts: heads of networks and their lieutenants,
/// as positions in `f`, with how many adults each speaks for. A lieutenant's
/// people aren't counted again for the head above.
fn backers(f: &Factions) -> Vec<(usize, usize)> {
    let matters = |i: usize| {
        !f.clients(i).is_empty() && (f.root[i] as usize == i || f.patron[f.patron[i] as usize] == social::NONE)
    };
    (0..f.len())
        .filter(|&i| matters(i))
        .map(|i| {
            let below: usize = f.clients(i).iter().map(|&c| c as usize).filter(|&c| matters(c)).map(|c| f.following(c).len()).sum();
            (i, f.following(i).len() - below)
        })
        .collect()
}

/// Who could lead after `last`: those named by the estate, the last chief's
/// close kin, every leader ambitious enough to want it, captains of warbands, and
/// the heads of rich merchant houses.
fn hopefuls(world: &World, f: &Factions, last: Option<SimId>, named: SimId, backers: &[(usize, usize)]) -> Vec<SimId> {
    let mut out = vec![named];
    for &id in &f.adults {
        let s = world.sim(id);
        let kin = last.is_some_and(|l| l != id && social::close_kin(s, world.sim(l)));
        let leads = || s.t(Trait::Ambition) > AMBITION && backers.iter().any(|&(i, _)| f.adults[i] == id);
        // Captains with enough people behind them need no one's leave.
        let captain = || warbands::war_party(world, id).is_some();
        if id != named && !s.is_bound(world.month) && (Some(id) == last || kin || leads() || captain() || guilds::patrician(world, id)) {
            out.push(id);
        }
    }
    out
}

/// Who could stand if this ruler died today. The estate still goes to the strongest client.
pub(crate) fn can_name(world: &World, f: &Factions, chief: SimId) -> Result<Vec<SimId>, String> {
    let regime = world.tribe.state.regime;
    if crate::statecraft::on(world) && crate::statecraft::named_after(world, Some(chief)).is_some() {
        return Err(format!("under {} the seat passes by custom without asking your wish", regime.name()));
    }
    if !world.cfg.breakups { return Err("your people's custom gives your wish no weight".into()); }
    let heir = crate::life::network_heir(world, chief).ok_or("you have no free adult follower to inherit your following")?;
    Ok(hopefuls(world, f, Some(chief), heir, &backers(f)).into_iter().filter(|&x| x != chief).collect())
}

pub(crate) fn wish(world: &World, last: SimId, hopefuls: &[SimId]) -> Option<SimId> {
    if let Some((by, x)) = world.tribe.wish.filter(|&(_, x)| hopefuls.contains(&x)) && by == last {
        return Some(x);
    }
    let old = world.sim(last);
    let best = |&a: &SimId, &b: &SimId| liking(world, old, world.sim(a)).total_cmp(&liking(world, old, world.sim(b)));
    hopefuls.iter().copied().filter(|&c| c != last).max_by(best)
}

/// What the tribe's custom says for each hopeful, 0 to 1.
fn customary(world: &World, last: Option<SimId>, hopefuls: &[SimId]) -> Vec<f32> {
    let strongest = hopefuls.iter().map(|&c| world.sim(c).combat_power(world)).fold(1.0f32, f32::max);
    let child = |c: SimId| last.is_some_and(|l| world.sim(l).children.contains(&c));
    let eldest = hopefuls.iter().copied().filter(|&c| child(c)).max_by_key(|&c| (crate::descent::first(world, world.sim(c)), world.sim(c).age));
    hopefuls
        .iter()
        .map(|&c| match world.tribe.election {
            ElectionMethod::Tournament => world.sim(c).combat_power(world) / strongest,
            ElectionMethod::Elder => (world.sim(c).age as f32 / ELDER_AGE).min(1.0),
            // Equals look for the best of them, whoever their parents were.
            ElectionMethod::Hereditary if Some(c) == eldest => nobility::hereditary(world),
            ElectionMethod::Hereditary if child(c) => 0.5 * nobility::hereditary(world),
            ElectionMethod::Hereditary => 0.0,
            // Every voice counts for itself; nothing else is laid down.
            ElectionMethod::Vote => 0.0,
        })
        .collect()
}

/// How much `v` would like `c` to lead, from about -1 to 1.5.
pub fn liking(world: &World, v: &Sim, c: &Sim) -> f32 {
    if v.id == c.id {
        return 0.5 + v.t(Trait::Ambition) / 100.0;
    }
    let mut liking = 0.4 * social::renown(c) + 0.2 * c.t(Trait::Generosity) / 100.0 + 0.1 * c.t(Trait::Attractiveness) / 100.0;
    if social::close_kin(v, c) {
        liking += 0.2 + 0.4 * social::kin_bias(v);
    }
    if social::patrons_of(world, v.id).any(|p| p == c.id) || social::patrons_of(world, c.id).any(|p| p == v.id) {
        liking += 0.3 * v.t(Trait::Loyalty) / 100.0;
    }
    if social::allies_of(world, social::leader_of(world, v.id)).contains(&social::leader_of(world, c.id)) {
        liking += 0.2;
    }
    if let Some(b) = warbands::led_by(world, c.id) {
        if warbands::comrades(world, v.id, c.id) {
            liking += CAPTAIN + CAPTAIN_TOGETHER * world.warbands[b].cohesion;
        }
        liking += MARTIAL * warbands::renown(c) * world.tribe.customs[culture::FEROCITY];
    }
    liking += tongue::sympathy(world, v, c);
    liking += nobility::deference(world, v, c) * crate::gentry::by_right(world);
    liking += letters::old_blood(world, c);
    liking += reputation::regard(world, c.id);
    let wants = |s: &Sim| {
        let mut pref = culture::preference(s, world.tribe.standing.get(&s.id).copied());
        crate::unfree::hereditary(world, s, &mut pref);
        pref
    };
    liking -= culture::GAP_GRIEVANCE * culture::gap(wants(v), wants(c));
    liking -= v.grudges.iter().filter(|g| g.against == c.id).map(|g| g.weight).fold(0.0, f32::max);
    if crate::honors::on(world) {
        liking += crate::honors::regard(world, c.id);
    }
    liking - crate::descent::slight(world, c)
}

/// The sworn stand behind their captain, if that is who they would rather have
/// lead than whoever speaks for them: they count with the captain instead.
fn speak_for_the_sworn(world: &World, f: &Factions, hopefuls: &[SimId], backers: &mut Vec<(usize, usize)>) {
    for &captain in hopefuls {
        let Some((b, at)) = warbands::war_party(world, captain).zip(f.pos_of(captain)) else { continue };
        for m in warbands::warriors(world, b) {
            let Some(mut i) = f.pos_of(m) else { continue };
            // The nearest above them who has a say.
            let speaker = loop {
                if let Some(k) = backers.iter().position(|x| x.0 == i) {
                    break Some(k);
                }
                if f.patron[i] == social::NONE {
                    break None;
                }
                i = f.patron[i] as usize;
            };
            // Those with people of their own speak for themselves.
            let own = m != captain && f.pos_of(m) == speaker.map(|k| backers[k].0);
            if own || speaker.is_some_and(|k| backers[k].0 == at) {
                continue;
            }
            if let Some(k) = speaker {
                let patron = world.sim(f.adults[backers[k].0]);
                if m != captain && liking(world, world.sim(m), patron) >= liking(world, world.sim(m), world.sim(captain)) {
                    continue;
                }
                backers[k].1 = backers[k].1.saturating_sub(1);
            }
            match backers.iter_mut().find(|x| x.0 == at) {
                Some(x) => x.1 += 1,
                None => backers.push((at, 1)),
            }
        }
    }
}

/// The tribe settles who follows the dead chief: whoever gathers the most
/// backing. `heir` has the dead chief's network and always stands.
pub fn succeed(world: &mut World, f: &Factions, heir: SimId) -> SimId {
    let last = world.tribe.last_chief;
    let mut backers = backers(f);
    let hopefuls: Vec<SimId> =
        hopefuls(world, f, last, heir, &backers).into_iter().filter(|&c| world.sim(c).alive).collect();
    if world.cfg.warbands {
        speak_for_the_sworn(world, f, &hopefuls, &mut backers);
    }
    let custom = customary(world, last, &hopefuls);
    let wish = last.and_then(|l| wish(world, l, &hopefuls));
    let mut views: Vec<Vec<f32>> = backers
        .iter()
        .map(|&(i, _)| {
            let v = world.sim(f.adults[i]);
            // The dead chief's people went to the heir with everything else.
            let theirs = social::leader_of(world, v.id) == heir;
            hopefuls
                .iter()
                .zip(&custom)
                .map(|(&c, &custom)| {
                    let asked = if theirs && Some(c) == wish { WISH * v.t(Trait::Loyalty) / 100.0 } else { 0.0 };
                    liking(world, v, world.sim(c)) + CUSTOM * custom + asked + crate::legitimacy::blood(world, last, c)
                })
                .collect()
        })
        .collect();
    let mut people_behind: Vec<usize> = backers.iter().map(|b| b.1).collect();
    // Priests speak for the faithful, and mind most what a hopeful believes.
    let (priests, weight) = belief::voices(world);
    for p in priests.into_iter().map(|p| world.sim(p)) {
        let view = |(&c, &custom): (&SimId, &f32)| liking(world, p, world.sim(c)) + CUSTOM * custom + belief::blessing(world, world.sim(c)) + crate::legitimacy::blood(world, last, c);
        views.push(hopefuls.iter().zip(&custom).map(view).collect());
        people_behind.push(weight);
    }
    // The heads of guilds speak for their members, and mind most whether a
    // hopeful would let them be.
    for (m, members) in guilds::voices(world) {
        let master = world.sim(m);
        let view = |(&c, &custom): (&SimId, &f32)| liking(world, master, world.sim(c)) + CUSTOM * custom + guilds::blessing(world, master, world.sim(c));
        views.push(hopefuls.iter().zip(&custom).map(view).collect());
        people_behind.push(members);
    }
    let Some((won, behind, rival)) = most_backed(&views, &people_behind, hopefuls.len()) else { return heir };
    let winner = hopefuls[won];
    if let Some((r, against)) = rival {
        world.stats.contested_successions += 1;
        let tribe = world.tribe.id;
        let text = format!(
            "{} had more backing than {} to lead the {}: leaders of {behind} grown people against {against}",
            person(winner),
            person(hopefuls[r]),
            people(tribe)
        );
        world.chronicle(ChronicleKind::Leadership, 1, tribe, text);
    }
    winner
}

/// Everyone backs their favourite; the least backed drops out and their
/// backers turn to the next. The winner, who stood behind them at the last,
/// and the last rival who had anyone left behind them.
pub(crate) type Outcome = (usize, usize, Option<(usize, usize)>);
pub(crate) fn most_backed(views: &[Vec<f32>], weight: &[usize], hopefuls: usize) -> Option<Outcome> {
    if views.is_empty() {
        return None;
    }
    let mut standing: Vec<usize> = (0..hopefuls).collect();
    let mut rival = None;
    loop {
        let mut backing = vec![0; hopefuls];
        for (view, w) in views.iter().zip(weight) {
            // Ties go to the earlier one: the heir comes first.
            let best = standing.iter().copied().reduce(|a, b| if view[b] > view[a] { b } else { a })?;
            backing[best] += w;
        }
        if standing.len() == 2 && backing[standing[0]].min(backing[standing[1]]) > 0 {
            let r = if backing[standing[1]] > backing[standing[0]] { standing[0] } else { standing[1] };
            let w = if r == standing[0] { standing[1] } else { standing[0] };
            rival = Some((w, backing[w], Some((r, backing[r]))));
        }
        if standing.len() == 1 {
            return rival.or(Some((standing[0], backing[standing[0]], None)));
        }
        let least = standing.iter().copied().reduce(|a, b| if backing[b] <= backing[a] { b } else { a })?;
        standing.retain(|&c| c != least);
    }
}

/// The month after someone new took the seat from `last`: leaders and passed-over
/// hopefuls who like the new chief much less than their favourite may walk out,
/// and others who feel the same join them. True if the tribe broke, or is at war with itself.
pub fn walk_out(world: &mut World, f: &Factions, last: SimId) -> bool {
    let Some(chief) = world.tribe.chief else { return false };
    let Some(seat) = f.pos_of(chief) else { return false };
    let backers = backers(f);
    let hopefuls: Vec<SimId> = hopefuls(world, f, Some(last), chief, &backers);
    let apart = 1.0 - world.tribe.cohesion;
    let bold = |s: &Sim| (1.5 - s.t(Trait::Loyalty) / 100.0) * (0.5 + s.t(Trait::Ambition) / 100.0);

    // Who has a say, and what they'd rather have had.
    let mut say = backers.clone();
    for &c in &hopefuls {
        let i = f.pos_of(c).expect("a living adult here");
        if !say.iter().any(|s| s.0 == i) {
            say.push((i, 1));
        }
    }
    let mut out: Vec<(usize, usize, SimId)> = Vec::new();
    for (i, weight) in say {
        let v = world.sim(f.adults[i]);
        if i == seat || v.is_bound(world.month) || marriage::married(v, chief) {
            continue;
        }
        let now = liking(world, v, world.sim(chief));
        let rather = hopefuls.iter().map(|&c| (c, liking(world, v, world.sim(c)))).fold((chief, now), |a, b| if b.1 > a.1 { b } else { a });
        let chance = LEAVE * apart * apart * bold(v) * (rather.1 - now);
        if world.rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
            out.push((i, weight, rather.0));
        }
    }
    // They gather behind the favourite with the most behind them who goes too,
    // or failing that, the strongest of those who go.
    let behind = |id: SimId| out.iter().filter(|o| o.2 == id).map(|o| o.1).sum::<usize>();
    let Some(&(first, ..)) = out.iter().reduce(|a, b| {
        let key = |o: &(usize, usize, SimId)| (behind(f.adults[o.0]), o.1);
        if key(b) > key(a) { b } else { a }
    }) else {
        return false;
    };
    let leader = f.adults[first];
    let mut leaving = vec![first];
    leaving.extend(out.iter().map(|o| o.0).filter(|&i| i != first));

    // Word goes round: anyone else, whoever they follow, who would rather have
    // this leader than the new chief may come along, with whoever follows them.
    let mut drawn = 0;
    for i in 0..f.len() {
        let v = world.sim(f.adults[i]);
        if i == seat || v.is_bound(world.month) || marriage::married(v, chief) {
            continue;
        }
        if leaving.iter().any(|&l| i == l || f.is_below(i, l)) {
            continue;
        }
        let rather = liking(world, v, world.sim(leader)) - liking(world, v, world.sim(chief)) + 0.2 * v.grievance.min(2.0);
        let chance = FOLLOW * apart * bold(v) * rather;
        if world.rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
            leaving.push(i);
            drawn += 1;
        }
    }
    // Those already under someone who goes need no telling.
    let all = leaving.clone();
    leaving.retain(|&i| i == first || !all.iter().any(|&l| f.is_below(i, l)));

    // The chief stays, whoever they once followed.
    if leaving.iter().any(|&l| f.is_below(seat, l)) {
        return false;
    }
    // Someone with enough behind them would sooner have the seat than another country.
    let was = world.tribe.state.regime;
    if crate::civil::takes_up_arms(world, crate::civil::Spark::Succession, chief, leader, was) {
        return true;
    }
    let (leave, stay) = social::split_adult_counts(world, f, &leaving);
    if leave < MIN_SIDE || stay < MIN_SIDE || !crate::realms::would_leave(world, f, &leaving) {
        return false;
    }
    match crate::breakaway::way_out(world, f, &leaving) {
        Way::Open => {}
        Way::Barred => return false,
        Way::War => return true,
    }
    social::change_patron(world, leader, None);
    for &i in &leaving[1..] {
        social::change_patron(world, f.adults[i], Some(leader));
    }
    let tribe = world.tribe.id;
    let text = format!("{} would not follow {}, the new chief, and led {leave} grown people away from the {}", person(leader), person(chief), people(tribe));
    world.chronicle(ChronicleKind::Leadership, 2, tribe, text);
    social::split(world, f, &leaving);
    world.stats.chiefs_refused += 1;
    world.stats.drawn_away += drawn;
    true
}

/// Whether the new chief took the dead one's own network, or came from outside.
pub fn seat(world: &mut World, f: &Factions, heir: SimId, winner: SimId) -> bool {
    let inside = f.pos_of(heir).zip(f.pos_of(winner)).is_some_and(|(h, w)| f.is_below(w, h));
    if inside {
        politics::replace_network_head(world, heir, winner);
    }
    inside
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::ages;
    use crate::world::Config;

    /// One tribe of grown, single, unrelated people of middling character, in
    /// networks of the sizes given. Returns the network heads.
    fn world(networks: &[usize]) -> (World, Vec<SimId>) {
        let cfg = Config {
            grid: 8,
            founding_tribes: 1,
            starting_population: networks.iter().sum::<usize>() as u32,
            camps: false,
            ancestors: false,
            ..Config::flat()
        };
        let mut w = World::new(cfg, 42);
        w.activate(0);
        let m = w.tribe.members.clone();
        for &id in &m {
            let s = w.sim_mut(id);
            s.age = ages::ADULT + 100;
            s.partner = None;
            s.prestige = 0.0;
            s.norms = Default::default();
            for t in Trait::ALL {
                s.traits.set(t, 40.0);
            }
        }
        let (mut heads, mut at) = (Vec::new(), 0);
        for &n in networks {
            heads.push(m[at]);
            for &id in &m[at + 1..at + n] {
                w.sim_mut(id).patron = Some(m[at]);
            }
            at += n;
        }
        (w, heads)
    }

    fn succeed_in(w: &mut World, heir: SimId) -> SimId {
        let f = Factions::build(w);
        let won = succeed(w, &f, heir);
        f.release(w);
        won
    }

    #[test]
    fn the_one_with_the_most_backing_succeeds() {
        // Two ambitious outsiders, one of them known to be generous.
        let (mut w, h) = world(&[10, 8, 12]);
        for id in [h[1], h[2]] {
            w.sim_mut(id).traits.set(Trait::Ambition, 90.0);
        }
        w.sim_mut(h[2]).traits.set(Trait::Generosity, 100.0);
        assert_eq!(succeed_in(&mut w, h[0]), h[2], "the smallest network's leader drops out and backs them: 20 against 10");
        w.sim_mut(h[0]).mother = Some(h[1]);
        w.sim_mut(h[1]).children = vec![h[0]];
        w.sim_mut(h[0]).traits.set(Trait::KinPreference, 100.0);
        w.sim_mut(h[0]).traits.set(Trait::Ambition, 0.0);
        assert_eq!(succeed_in(&mut w, h[0]), h[1], "the heir would rather see a parent lead: 18 against 12");
        assert_eq!(w.stats.contested_successions, 2);
    }

    #[test]
    fn backers_of_no_hopers_turn_to_their_next_choice() {
        let views = vec![vec![1.0, 0.0, 0.0], vec![0.0, 1.0, 0.5], vec![0.0, 0.2, 1.0]];
        // 0 leads at first, but 2's backers would rather have 1.
        assert_eq!(most_backed(&views, &[10, 8, 6], 3), Some((1, 14, Some((0, 10)))));
        assert_eq!(most_backed(&views[..1], &[10], 3), Some((0, 10, None)));
        assert_eq!(most_backed(&[], &[], 3), None);
    }

    #[test]
    fn everyone_is_counted_once() {
        let (mut w, h) = world(&[10, 6]);
        // One of the first network has two followers of their own.
        let m = w.tribe.members.clone();
        w.sim_mut(m[2]).patron = Some(m[1]);
        w.sim_mut(m[3]).patron = Some(m[1]);
        let f = Factions::build(&mut w);
        let mut counted: Vec<(SimId, usize)> = backers(&f).iter().map(|&(i, n)| (f.adults[i], n)).collect();
        f.release(&mut w);
        counted.sort_unstable();
        assert_eq!(counted, vec![(h[0], 7), (m[1], 3), (h[1], 6)]);
    }

    #[test]
    fn kin_and_kindness_are_liked_and_grudges_and_strange_ways_are_not() {
        let (mut w, h) = world(&[5, 5]);
        let plain = liking(&w, w.sim(h[0]), w.sim(h[1]));
        w.sim_mut(h[1]).norms[culture::FEROCITY] = 1.0;
        assert!(liking(&w, w.sim(h[0]), w.sim(h[1])) < plain);
        w.sim_mut(h[1]).norms[culture::FEROCITY] = 0.0;
        w.sim_mut(h[1]).traits.set(Trait::Generosity, 100.0);
        assert!(liking(&w, w.sim(h[0]), w.sim(h[1])) > plain);
        w.sim_mut(h[1]).mother = Some(h[0]);
        assert!(liking(&w, w.sim(h[0]), w.sim(h[1])) > plain + 0.2);
        w.sim_mut(h[0]).grudges.push(crate::violence::Grudge { against: h[1], weight: 1.0, cause: crate::violence::Cause::Beaten, feud: None });
        assert!(liking(&w, w.sim(h[0]), w.sim(h[1])) < plain);
    }

    /// The second network's head hates the new chief, 40 times over: how often
    /// the tribe broke, and how many were drawn from the chief's own network.
    fn hated(networks: &[usize]) -> (u32, u32) {
        let (mut broke, mut drawn) = (0, 0);
        for seed in 0..40 {
            let (mut w, h) = world(networks);
            w.rng = rand::SeedableRng::seed_from_u64(seed);
            w.tribe.cohesion = 0.0;
            w.tribe.chief = Some(h[0]);
            let last = *w.tribe.members.last().unwrap();
            w.sim_mut(h[1]).traits.set(Trait::Ambition, 100.0);
            w.sim_mut(h[1]).traits.set(Trait::Loyalty, 0.0);
            w.sim_mut(h[1]).traits.set(Trait::Generosity, 100.0);
            let f = Factions::build(&mut w);
            let gone = walk_out(&mut w, &f, last);
            f.release(&mut w);
            assert_eq!(gone, !w.new_tribes.is_empty());
            assert!(w.tribe.members.contains(&h[0]), "the chief stays");
            broke += gone as u32;
            drawn += w.stats.drawn_away;
            if gone {
                assert_eq!(w.sim(h[1]).patron, None);
                assert!(w.new_tribes[0].members.contains(&h[1]));
                for members in [&w.tribe.members, &w.new_tribes[0].members] {
                    assert!(members.iter().filter(|&&m| w.sim(m).is_adult()).count() >= MIN_SIDE);
                    assert!(members.iter().all(|&m| w.sim(m).patron.is_none_or(|p| members.contains(&p))));
                }
            }
        }
        (broke, drawn)
    }

    #[test]
    fn the_disappointed_leave_and_draw_others_along() {
        let (broke, drawn) = hated(&[25, 20]);
        assert!(broke > 20, "{broke} of 40");
        assert!(drawn > 0, "some of the chief's own people went too");
        assert_eq!(hated(&[10, 5]).0, 0, "too few to break up");
    }

    #[test]
    fn priests_speak_for_a_devout_hopeful_of_their_faith_and_against_a_heretic() {
        // Two outsiders with as many people each; the heretic is the more generous.
        let settled = |priest: bool, belief: bool| {
            let (mut w, h) = world(&[4, 10, 10]);
            (w.cfg.belief, w.tribe.faith, w.tribe.customs[culture::FAITH]) = (belief, 1, 1.0);
            for s in &mut w.sims {
                s.faith = 1;
            }
            for id in [h[1], h[2]] {
                w.sim_mut(id).traits.set(Trait::Ambition, 90.0);
            }
            w.sim_mut(h[2]).traits.set(Trait::Generosity, 100.0);
            w.sim_mut(h[2]).faith = 2;
            w.sim_mut(h[1]).norms[culture::FAITH] = 0.9;
            // The heir's own people would rather have neither.
            let p = w.tribe.members[1];
            w.sim_mut(p).role = priest.then_some(crate::specialists::Role::Priest);
            w.sim_mut(p).norms[culture::FAITH] = 0.9;
            let won = succeed_in(&mut w, h[0]);
            if won == h[1] { "devout" } else if won == h[2] { "heretic" } else { "heir" }
        };
        assert_eq!([settled(false, true), settled(true, true), settled(true, false)], ["heretic", "devout", "heretic"]);
    }
}
