//! How far the chief's word carries. A runner follows the same paths as a
//! trader. A governor can speak for the chief at the other end of the road,
//! but the people there may have known the governor a good deal longer.

use crate::genes::Trait;
use crate::land::{NO_OWNER, Outfit};
use crate::names::Language;
use crate::sim::SimId;
use crate::social::{self, Factions};
use crate::world::{ChronicleKind, Tribe, World, people, person};
use crate::{belief, culture, herds, intertribal, marriage, pantheon, statecraft, tech, trade, tribute};
use rand::Rng;

#[derive(Clone, Debug, Default)]
pub struct Realm {
    pub seat: Option<usize>,
    pub provinces: Vec<Province>,
    pub beaten_until: u32,
    /// An overlord, the start of this bond and how far the two courts have come.
    court: Option<(u32, u32, f32)>,
    /// By parcel, renewed each year and whenever the seat moves.
    reach: Vec<f32>,
}

#[derive(Clone, Debug)]
pub struct Province {
    pub old: u32,
    pub name: String,
    pub cells: Vec<usize>,
    pub governor: Option<SimId>,
    pub grievance: f32,
    language: Language,
    customs: culture::Customs,
    faith: u32,
    attachment: f32,
    stirred: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Tally {
    pub drawn_in: u32,
    pub revolts: u32,
    pub restored: u32,
    pub first: Option<u32>,
}

#[derive(Clone, Debug, Default)]
pub struct Year {
    pub land: f32,
    pub people: f32,
    pub pieces: f32,
    pub provinces: usize,
    pub revolts: u32,
}

/// Land one can walk to without leaving one's people. Even a short crossing
/// counts as another piece on the map.
fn connected(world: &World, from: usize, cells: &[usize]) -> Vec<usize> {
    let mut found = vec![from];
    let mut i = 0;
    while i < found.len() {
        for n in world.land.neighbours(found[i]) {
            if cells.contains(&n) && !found.contains(&n) {
                found.push(n);
            }
        }
        i += 1;
    }
    found
}

fn pieces(world: &World, cells: &[usize]) -> usize {
    let mut left = cells.to_vec();
    let mut count = 0;
    while let Some(&start) = left.last() {
        let part = connected(world, start, &left);
        left.retain(|c| !part.contains(c));
        count += 1;
    }
    count
}

pub(crate) fn year(world: &World) -> Year {
    if !world.cfg.realms {
        return Year::default();
    }
    let mut y = Year { revolts: world.stats.realms.revolts, ..Year::default() };
    let mut n = 0;
    let mut largest = (0, 0);
    for t in world.landed().filter(|t| !t.cells.is_empty()) {
        n += 1;
        largest = largest.max((t.cells.len(), world.tribe_population(t).count()));
        y.pieces += pieces(world, &t.cells) as f32;
        y.provinces += t.realm.provinces.len();
    }
    y.pieces /= n.max(1) as f32;
    y.land = largest.0 as f32 / (0..world.land.len()).filter(|&c| world.land.is_passable(c)).count().max(1) as f32;
    y.people = largest.1 as f32 / world.population().count().max(1) as f32;
    y
}

pub(crate) fn report(worlds: &[World]) {
    for w in worlds.iter().filter(|w| w.cfg.realms) {
        let y = year(w);
        let t = &w.stats.realms;
        println!("Realms (seed {}): the largest holds {:.1}% of the land and {:.1}% of the people. {:.2} pieces per realm, {} provinces", w.seed, y.land * 100.0, y.people * 100.0, y.pieces, y.provinces);
        println!("{} tributaries drawn in, {} provinces rose and {} won their freedom", t.drawn_in, t.revolts, t.restored);
    }
}

fn seat(world: &World, t: &Tribe) -> Option<usize> {
    let chief = world.sim(t.chief?);
    if !chief.alive || t.outcast.is_some() {
        return None;
    }
    let weight = |c: usize| {
        let here = world.tribe_population(t).filter(|s| s.camp == c).count() as f32;
        let walls = world.land.wall[c] + world.land.fort[c];
        (here + 4.0 * walls + 2.0) * if c == chief.camp { 1.6 } else { 1.0 } * if Some(c) == t.realm.seat { 1.4 } else { 1.0 }
    };
    t.cells.iter().copied().max_by(|&a, &b| weight(a).total_cmp(&weight(b)).then(b.cmp(&a)))
}

fn distances(world: &World, t: &Tribe, from: usize) -> Vec<f32> {
    let boats = tech::sails(world, t);
    let mounted = herds::riding(world, &t.members);
    // How many kilometres over good ground one can be away and still
    // expect an answer half as often as at the seat.
    let timely = 15.0 * (1.0 + mounted + t.records);
    let mut word = vec![0.0; world.land.len()];
    let home = connected(world, from, &t.cells);
    for &c in &t.cells {
        for at in std::iter::once(c).chain(world.land.neighbours(c)) {
            if word[at] > 0.0 || world.land.is_sea(at) {
                continue;
            }
            let Some((_, cost)) = trade::route(world, from, at, 0.5, boats) else { continue };
            let near = home.contains(&at) || world.land.neighbours(at).iter().any(|n| home.contains(n));
            let km = cost * world.land.parcel_meters / 1000.0;
            word[at] = if near { 1.0 } else if boats { 0.65 } else { 0.3 } / (1.0 + (km / timely).powi(2));
        }
    }
    word
}

pub(crate) fn seats(world: &mut World) {
    if !world.cfg.realms {
        return;
    }
    for i in 0..world.tribes.len() {
        let t = &world.tribes[i];
        if !world.month.is_multiple_of(12) && t.realm.seat.is_some_and(|c| t.cells.contains(&c)) && t.chief.is_some() {
            continue;
        }
        let chosen = seat(world, t);
        if chosen.is_some() || t.realm.seat.is_some() {
            let reach = chosen.map_or_else(Vec::new, |c| distances(world, t, c));
            let realm = &mut world.tribes[i].realm;
            (realm.seat, realm.reach) = (chosen, reach);
        }
    }
}

fn reach(t: &Tribe, c: usize) -> f32 {
    let word = t.realm.reach.get(c).copied().unwrap_or(0.5);
    if t.state.governors.iter().any(|g| g.cell == c) || t.realm.provinces.iter().any(|p| p.governor.is_some() && p.cells.contains(&c)) {
        word + 0.3 * (1.0 - word)
    } else {
        word
    }
}

pub(crate) fn hold(world: &World, t: &Tribe, c: usize) -> f32 {
    if !world.cfg.realms {
        return 1.0;
    }
    let beside = world.land.neighbours(c).iter().filter(|&&n| world.land.owner[n] == t.id).count();
    let close = match beside {
        0 => 0.25,
        1 => 0.85,
        n => 1.0 + 0.18 * (n - 1) as f32,
    };
    close * (0.45 + reach(t, c))
}

pub(crate) fn can_shift(world: &World, i: usize, old: usize, best: usize) -> bool {
    let t = &world.tribes[i];
    if t.realm.seat == Some(old) {
        return false;
    }
    let mut next = t.cells.clone();
    next.retain(|&c| c != old);
    next.push(best);
    pieces(world, &next) <= pieces(world, &t.cells)
}

/// A chief can expect dues from neighbours they can actually hold.
pub(crate) fn prize(world: &World, t: &Tribe, b: usize) -> f32 {
    if !world.cfg.realms {
        return 1.0;
    }
    let land = &world.tribes[b].cells;
    let best = land.iter().map(|&c| hold(world, t, c)).fold(0.0f32, f32::max);
    best * (1.0 + world.tribes[b].surplus.min(1.0))
}

pub(crate) fn rooted(world: &World, t: &Tribe) -> bool {
    t.outcast.is_none() && !t.nomads && (t.cells.iter().any(|&c| world.land.plots[c] > 0 || world.land.wall[c] > 0.0)
        || world.tribe_population(t).any(|s| !s.fields.is_empty()))
}

/// A quarrel may part two networks without parting the people. Who would
/// mind the fields while the others stand watch? Who would feed them?
pub(crate) fn would_leave(world: &mut World, f: &Factions, leaders: &[usize]) -> bool {
    let t = &world.tribe;
    if !world.cfg.realms || !rooted(world, t) {
        return true;
    }
    let going = social::leaving(world, f, leaders);
    let grown: Vec<_> = going.iter().map(|&id| world.sim(id)).filter(|s| s.alive && s.is_adult()).collect();
    let n = grown.len() as f32;
    if n < 10.0 || t.chief.is_some_and(|c| going.contains(&c)) || t.cells.len() < 2 && world.land.open_frontier(&t.cells, tech::outfit(world, t)).is_empty() {
        return false;
    }
    let here = world.sim(f.adults[leaders[0]]).camp;
    let stores = world.tribe_population(t).map(|s| s.store).sum::<f32>();
    let own = grown.iter().map(|s| s.store).sum::<f32>();
    let walls = t.cells.iter().map(|&c| world.land.wall[c] + world.land.fort[c]).sum::<f32>();
    let trade = world.markets.iter().any(|m| m.tribe == t.id && m.deals > 0);
    let kin = grown.iter().filter(|s| social::kin_of(world, s.id).iter().any(|k| !going.contains(k) && t.members.contains(k))).count() as f32 / n;
    let fields = grown.iter().filter(|s| s.fields.iter().any(|p| p.cell == here)).count() as f32 / n;
    let lost = (stores - own).max(0.0) / t.members.len() as f32;
    let shelter = (f.len() as f32 / n).min(6.0) * reach(t, here);
    let cost = 1.0 + lost.min(2.0) + walls.min(2.0) + kin + trade as u8 as f32 + shelter;
    let stand = (n / 30.0).min(1.0) * (0.35 + fields + (own / n).min(1.0));
    let want = world.sim(f.adults[leaders[0]]).grievance.clamp(0.25, 2.0);
    world.realms_rng.gen_bool((stand * want / cost).min(1.0) as f64)
}

/// First take the ground the households work. From there take adjoining
/// parcels, leaving the parent a way through to its other camps if possible.
pub(crate) fn allot(world: &mut World, parent: usize, band: &mut Tribe, wanted: usize, outfit: Outfit) -> Vec<usize> {
    let mut holy = Vec::new();
    if !band.cells.is_empty() {
        return holy; // A province has already taken its own land.
    }
    let mut homes = vec![0.0f32; world.land.len()];
    for s in world.tribe_population(band) {
        if let Some(x) = homes.get_mut(s.camp) {
            *x += 1.0;
        }
        for field in &s.fields {
            homes[field.cell] += 2.0;
        }
    }
    let mut migrated = true;
    while band.cells.len() < wanted {
        let t = &world.tribes[parent];
        let start = band.cells.is_empty();
        let mut choice = world.land.open_frontier(if start { &t.cells } else { &band.cells }, outfit);
        if t.cells.len() > 1 {
            choice.extend(t.cells.iter().copied().filter(|&c| t.realm.seat != Some(c)));
        }
        let score = |c: usize| {
            let held = world.land.owner[c] == t.id;
            let beside = world.land.neighbours(c).iter().filter(|n| band.cells.contains(n)).count();
            let compact = start || beside > 0;
            let price = if held {
                let left: Vec<_> = t.cells.iter().copied().filter(|&x| x != c).collect();
                let cuts = pieces(world, &left) > pieces(world, &t.cells);
                hold(world, t, c) + if cuts { 8.0 } else { 0.0 } + if belief::holds(world, t, c) { 12.0 } else { 0.0 }
            } else {
                0.0
            };
            let near = world.land.neighbours(c).iter().map(|&n| homes[n]).sum::<f32>();
            let home = (homes[c] * 4.0 + near) / band.members.len().max(1) as f32;
            (compact, 3.0 * home + beside as f32 + world.land.appeal(c, outfit) - price)
        };
        let Some((c, _)) = choice.into_iter().map(|c| (c, score(c))).max_by(|a, b| a.1.0.cmp(&b.1.0).then(a.1.1.total_cmp(&b.1.1))) else { break };
        if world.land.owner[c] == t.id {
            migrated = false;
            if belief::holds(world, t, c) {
                holy.push(c);
            }
            world.tribes[parent].cells.retain(|&x| x != c);
        }
        world.claim(band, c);
    }
    world.stats.migrations += (migrated && band.cells.len() == wanted) as u32;
    holy
}

/// Land beyond another people's land. Even a neighbour has to be better
/// placed to keep it. Without one an empty camp may go back to the wild.
fn outlying(world: &mut World, i: usize) {
    let t = &world.tribes[i];
    let Some(seat) = t.realm.seat.filter(|c| t.cells.contains(c)) else { return };
    let home = connected(world, seat, &t.cells);
    if home.len() == t.cells.len() {
        return;
    }
    let far: Vec<_> = t.cells.iter().copied().filter(|c| !home.contains(c)).collect();
    for c in far {
        let t = &world.tribes[i];
        let ours = reach(t, c);
        let occupied = world.land.plots[c] > 0 || world.tribe_population(t).any(|s| s.camp == c);
        let neighbours = world.land.neighbouring_tribes(&[c], t.id);
        let best = neighbours.iter().filter_map(|&other| world.tribe_index(other)).filter(|&b| !world.tribes[b].members.is_empty())
            .map(|b| (b, hold(world, &world.tribes[b], c))).max_by(|a, b| a.1.total_cmp(&b.1));
        let pull = best.map_or(if occupied { 0.0 } else { 0.35 }, |x| x.1);
        let chance = (pull - ours).clamp(0.0, 1.0) * if occupied { 0.09 } else { 0.45 };
        if world.realms_rng.gen_bool(chance as f64) {
            world.tribes[i].cells.retain(|&x| x != c);
            world.land.owner[c] = if let Some((b, _)) = best {
                world.tribes[b].cells.push(c);
                world.tribes[b].id
            } else {
                NO_OWNER
            };
        }
    }
}

/// A province does not forget its old name merely because the court it
/// answers to has itself fallen.
pub(crate) fn inherit(world: &mut World, a: usize, b: usize) {
    if world.cfg.realms && !world.tribes[b].realm.provinces.is_empty() {
        let old = std::mem::take(&mut world.tribes[b].realm.provinces);
        world.tribes[a].realm.provinces.extend(old);
    }
}

pub(crate) fn province(world: &mut World, a: usize, b: usize, conquered: bool) {
    if !world.cfg.realms || world.tribes[b].outcast.is_some() {
        return;
    }
    let t = &world.tribes[b];
    let cells: Vec<_> = t.cells.iter().copied().filter(|c| !t.realm.provinces.iter().any(|p| p.cells.contains(c))).collect();
    let p = Province {
        old: t.id, name: t.name.clone(), cells, governor: t.chief, language: t.language.clone(),
        customs: t.customs, faith: t.faith, grievance: if conquered { 0.6 } else { 0.15 },
        attachment: 1.0, stirred: 0.0,
    };
    inherit(world, a, b);
    if !p.cells.is_empty() {
        world.tribes[a].realm.provinces.push(p);
    }
}

/// A court that sends grain year after year comes to depend on its protector.
/// A wedding, a child at court and guards paid for by the lord all hasten it.
fn closer(world: &mut World, b: usize) {
    let t = &world.tribes[b];
    let Some(bond) = t.pays_to else { return };
    let Some(a) = world.tribe_index(bond.to) else { return };
    let lord = &world.tribes[a];
    let Some(chief) = lord.chief.filter(|&c| world.sim(c).alive) else { return };
    if t.members.is_empty() || t.cells.is_empty() || lord.members.is_empty() || world.month < bond.since + 24
        || !rooted(world, lord) || crate::sieges::busy(world, t.id) || crate::sieges::busy(world, lord.id) {
        return;
    }
    let from = t.id;
    let word = t.cells.iter().map(|&c| reach(lord, c)).fold(0.0f32, f32::max);
    let kin = world.ties.iter().any(|tie| tie.between.contains(&from) && tie.between.contains(&lord.id));
    let strength = intertribal::defence(world, a) / intertribal::defence(world, b).max(1.0);
    let relies = (strength - 0.75).clamp(0.0, 2.0);
    let trust = pantheon::between(world, lord, t) + world.relation(from, lord.id).max(0.0);
    let guards = (world.sim(chief).store / 4.0).clamp(0.0, 1.0);
    let already = t.realm.court.filter(|&(id, since, _)| id == lord.id && since == bond.since).map_or(0.0, |x| x.2);
    let progress = already + word * relies * (0.4 + trust + guards + kin as u8 as f32) / 12.0;
    world.tribes[b].realm.court = Some((bond.to, bond.since, progress));
    if progress < 1.0 || !world.realms_rng.gen_bool((0.4 * progress).min(1.0) as f64) {
        return;
    }
    province(world, a, b, false);
    tribute::inherit(world, from, bond.to);
    world.tribes[b].pays_to = None;
    intertribal::take_in(world, b, a, chief, true);
    world.stats.realms.drawn_in += 1;
    let text = format!("The {} had paid tribute to the {} for {} years. Now {} ruled them both", people(from), people(bond.to), (world.month - bond.since) / 12, person(chief));
    world.chronicle(ChronicleKind::Tribe, 3, bond.to, text);
}

/// A governor can stay on under a new lord. When the post falls vacant
/// look first to people who live there and have the ear of the court.
fn governor(world: &World, p: &Province, locals: &[SimId]) -> Option<SimId> {
    let free = |id: SimId| world.tribe.chief != Some(id) && !world.sim(id).is_bound(world.month);
    if let Some(g) = p.governor.filter(|&g| locals.contains(&g) && free(g)) {
        return Some(g);
    }
    let claim = |id: SimId| {
        let s = world.sim(id);
        s.rank + s.t(Trait::Loyalty) / 100.0 + if world.tribe.state.governors.iter().any(|g| g.who == id) { 1.0 } else { 0.0 }
    };
    locals.iter().copied().filter(|&id| free(id)).max_by(|&a, &b| claim(a).total_cmp(&claim(b)))
}

/// The guard already kept in the province. Paying the fighters takes food
/// out of the ruler's store, and one store must serve every governor.
fn garrison(world: &mut World, chief: SimId, locals: &[SimId], word: f32) -> f32 {
    let guards: Vec<_> = locals.iter().copied().filter(|&id| {
        let s = world.sim(id);
        id != chief && (crate::specialists::is_fighter(s) || s.warband.is_some()) && social::leader_of(world, id) == chief
    }).collect();
    let pay = (world.sim(chief).store.max(0.0) / guards.len().max(1) as f32).min(0.5);
    world.sim_mut(chief).store -= pay * guards.len() as f32;
    for &id in &guards {
        world.sim_mut(id).store += pay;
    }
    guards.len() as f32 * pay * (1.0 + word)
}

/// A governor takes a share of the surplus. Some stays with the governor,
/// and more is eaten on the road when the court is far away.
fn dues(world: &mut World, chief: SimId, governor: SimId, locals: &[SimId], word: f32) -> f32 {
    let rate = 0.18 * statecraft::dues(world) * (1.5 - world.sim(chief).t(Trait::Generosity) / 100.0);
    let (mut paid, mut assessed) = (0.0, 0.0);
    for &id in locals {
        if id == governor || id == chief {
            continue;
        }
        let s = world.sim_mut(id);
        let tax = (s.store - 2.0).max(0.0) * rate;
        let grain = (s.grain - 2.0).max(0.0) * rate;
        let seed = s.seed;
        s.store -= tax;
        s.grain -= grain;
        if grain > 0.0 {
            crate::farm::add_grain(world.sim_mut(chief), grain * word, seed);
        }
        paid += tax;
        assessed += tax + grain;
    }
    let kept = paid * 0.5 * (1.0 - world.sim(governor).t(Trait::Generosity) / 100.0);
    world.sim_mut(governor).store += kept;
    world.sim_mut(chief).store += (paid - kept) * word;
    assessed / locals.len().max(1) as f32
}

/// Once a year, while the tribe is active. Those in the same camp as the
/// ruler have no need to wait for a governor or a collector.
fn unrest(world: &mut World, p: &mut Province) -> bool {
    let locals: Vec<_> = world.tribe_population(&world.tribe).filter(|s| s.alive && s.is_adult() && p.cells.contains(&s.camp)).map(|s| s.id).collect();
    let n = locals.len() as f32;
    p.governor = governor(world, p, &locals);
    let Some(g) = p.governor else { return false };
    let chief = world.tribe.chief;
    let home = world.tribe.realm.seat;
    let cell = world.sim(g).camp;
    let direct = reach(&world.tribe, cell);
    let word = direct + (1.0 - direct) * 0.5 * world.sim(g).t(Trait::Loyalty) / 100.0;
    let near = home.is_some_and(|c| p.cells.contains(&c));
    let (paid, guard) = match chief {
        Some(c) if !near => (dues(world, c, g, &locals, word), garrison(world, c, &locals, word)),
        _ => (0.0, 0.0),
    };
    let ruler = chief.map(|c| world.sim(c));
    let tongue = crate::tongue::ruler_tongue(world);
    let shares = |id: SimId| ruler.map_or(1.0, |r| 1.0 - pantheon::minds(world, r, world.sim(id)));
    let share = locals.iter().map(|&id| shares(id)).sum::<f32>() / n;
    let fraction = |test: &dyn Fn(SimId) -> bool| locals.iter().filter(|&&id| test(id)).count() as f32 / n;
    let foreign = if world.cfg.tongues { fraction(&|id| world.sim(id).tongue != tongue) } else { 0.0 };
    let wed = fraction(&|id| marriage::spouses(world.sim(id)).iter().any(|&x| !p.cells.contains(&world.sim(x).camp) || world.sim(id).tongue != world.sim(x).tongue));
    let hungry = fraction(&|id| world.sim(id).starvation > 0.0);
    let harsh = world.tribe.customs[culture::HARSHNESS];
    let silenced = belief::persecutor(world).is_some();
    let apart = culture::gap(p.customs, world.tribe.customs).min(1.0);
    let strangers = 0.62 * foreign + (1.0 - share) * if silenced { 0.8 } else { 0.42 } + 0.25 * apart;
    let burden = 0.22 * harsh + 0.25 * paid.min(1.0) + 0.32 * (1.0 - word);
    let ease = (1.0 - harsh) * (0.2 + share + 2.0 * wed);
    p.attachment *= (1.0 - 0.012 * ease).max(0.0);
    p.grievance += 0.22 * ((strangers * p.attachment + burden - 0.22 * ease).clamp(0.0, 1.5) - p.grievance);
    if near || n < 8.0 {
        return false;
    }

    let weak = ruler.is_none_or(|r| !r.is_adult() || world.month < world.tribe.chief_since + 24 || world.tribe.replaced.is_some());
    let beaten = world.month < world.tribe.realm.beaten_until;
    let empty = ruler.is_none_or(|r| r.store < 1.0);
    let crisis = 0.12 + weak as u8 as f32 + beaten as u8 as f32 + 0.45 * empty as u8 as f32 + 2.0 * hungry;
    let who = world.sim(g);
    let drive = who.t(Trait::Ambition) / 100.0 * (1.25 - who.t(Trait::Loyalty) / 100.0);
    let help = world.tribe_population(&world.tribe).filter(|s| s.is_adult() && !p.cells.contains(&s.camp)).count() as f32;
    let odds = n / (n + guard * 4.0 + word * help / crisis.max(0.25));
    let chance = p.grievance.powi(2) * (0.25 + drive) * (0.22 * crisis + p.stirred) * (0.35 + odds);
    p.stirred *= 0.5;
    if !world.realms_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
        return false;
    }
    world.stats.realms.revolts += 1;
    let won = world.realms_rng.gen_bool(odds as f64) && restore(world, p, &locals);
    let id = world.tribe.id;
    let end = if won { "and cast off their rule" } else { "but the governor could not hold the land" };
    let text = format!("{} led the {} against the {} {end}", person(g), people(p.old), people(id));
    world.chronicle(ChronicleKind::War, 3, id, text);
    if !won {
        p.grievance *= 0.5;
        p.governor = None;
    }
    won
}

fn restore(world: &mut World, p: &Province, locals: &[SimId]) -> bool {
    let go = locals.iter().copied().filter(|&id| !world.sim(id).is_bound(world.month) && world.tribe.chief != Some(id));
    let (leaving, divorces) = social::households(world, go);
    let stays = world.tribe_population(&world.tribe).filter(|s| s.is_adult() && !leaving.contains(&s.id)).count();
    if stays < 4 || world.tribe.chief.is_some_and(|c| leaving.contains(&c)) || p.cells.len() >= world.tribe.cells.len() {
        return false;
    }
    for (a, b) in divorces {
        marriage::unpair(world, a, b);
    }
    let id = world.next_tribe_id;
    world.next_tribe_id += 1;
    let mut t = Tribe::new(id, world.tribe.election);
    t.name = p.name.clone();
    t.language = p.language.clone();
    t.customs = p.customs;
    t.members = world.tribe.members.iter().copied().filter(|m| leaving.contains(m)).collect();
    t.cells = p.cells.clone();
    t.founding = Some((world.tribe.id, t.cells.len()));
    t.surplus = world.tribe.surplus;
    t.lessons = crate::lessons::taken_along(world);
    (t.era, t.reached, t.reached_at) = (world.tribe.era, world.tribe.reached, world.tribe.reached_at);
    (t.pantheon, t.calendar) = (world.tribe.pantheon.clone(), world.tribe.calendar.clone());
    world.tribe.cells.retain(|c| !t.cells.contains(c));
    for &c in &t.cells {
        world.land.owner[c] = id;
    }
    social::part(world, t, &leaving);
    world.stats.realms.restored += 1;
    true
}

fn provinces(world: &mut World) {
    let mut lands = std::mem::take(&mut world.tribe.realm.provinces);
    let mut news = Vec::new();
    lands.retain_mut(|p| {
        let before = world.stats.realms.revolts;
        let won = unrest(world, p);
        if world.stats.realms.revolts != before {
            news.push((p.old, p.language.family, p.faith, won));
        }
        !won && p.attachment > 0.1
    });
    for p in &mut lands {
        for &(old, language, faith, won) in &news {
            if old != p.old && (language == p.language.family || faith != 0 && faith == p.faith) {
                p.stirred += if won { 0.8 } else { 0.25 };
            }
        }
    }
    world.tribe.realm.provinces = lands;
    if news.iter().filter(|x| x.3).count() >= 2 {
        let id = world.tribe.id;
        world.chronicle(ChronicleKind::Tribe, 3, id, format!("One province after another threw off the rule of the {}. Their realm was coming apart", people(id)));
    }
}

pub(crate) fn month(world: &mut World) {
    if !world.cfg.realms {
        return;
    }
    let year = (world.month + 1).is_multiple_of(12);
    for i in 0..world.tribes.len() {
        if year {
            outlying(world, i);
        }
        if !world.tribes[i].realm.provinces.is_empty() {
            let t = &mut world.tribes[i];
            t.realm.provinces.retain_mut(|p| {
                p.cells.retain(|c| t.cells.contains(c));
                p.governor = p.governor.filter(|g| t.members.contains(g));
                !p.cells.is_empty()
            });
        }
    }
    if year {
        for i in 0..world.tribes.len() {
            if !world.tribes[i].realm.provinces.is_empty() && !world.tribes[i].members.is_empty() {
                world.activate(i);
                provinces(world);
                world.activate(i);
            }
        }
        for t in std::mem::take(&mut world.new_tribes) {
            let (id, from) = (t.id, t.founding.unwrap().0);
            world.settle(t);
            world.shift_relation(id, from, -0.8);
        }
        for b in 0..world.tribes.len() {
            closer(world, b);
        }
    }
    // A chronicler's distinction only. Nobody deciding whether to rebel
    // or march has a count of the island's parcels.
    if world.stats.realms.first.is_none() && let Some(t) = world.tribes.iter().find(|t| t.outcast.is_none() && !t.cells.is_empty() && !t.members.is_empty() && t.chief.is_some())
        && (0..world.land.len()).all(|c| world.land.is_sea(c) || world.land.owner[c] == t.id) {
        let id = t.id;
        world.stats.realms.first = Some(id);
        world.chronicle(ChronicleKind::Tribe, 3, id, format!("For the first time one people, the {}, ruled the whole island", people(id)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Config;

    fn two() -> World {
        let cfg = Config { realms: true, camps: true, founding_tribes: 2, across_km: 32.0, ..Config::bare() };
        let mut w = World::new(cfg, 17);
        for i in 0..2 {
            let home = i * 8;
            w.tribes[i].cells = (home..home + 8).collect();
            w.land.owner[home..home + 8].fill(i as u32);
            w.tribes[i].chief = Some(w.tribes[i].members[0]);
            for id in w.tribes[i].members.clone() {
                w.sim_mut(id).camp = home;
            }
        }
        seats(&mut w);
        w
    }

    #[test]
    fn roads_carry_word_and_a_seat_can_move() {
        let mut w = two();
        let t = &w.tribes[0];
        assert_eq!(t.realm.seat, Some(0));
        assert!(reach(t, 0) > reach(t, 1) && reach(t, 1) > reach(t, 3));
        let before = reach(t, 3);
        w.land.road.fill(1.0);
        seats(&mut w);
        assert!(reach(&w.tribes[0], 3) > before);
        for id in w.tribes[0].members.clone() {
            w.sim_mut(id).camp = 3;
        }
        seats(&mut w);
        assert_eq!(w.tribes[0].realm.seat, Some(3));
        assert!(!can_shift(&w, 0, 3, 10));
    }

    #[test]
    fn a_band_takes_the_ground_it_knows_in_one_piece() {
        let mut w = two();
        let mut band = Tribe::new(2, w.cfg.election);
        band.members = w.tribes[0].members.split_off(12);
        for &id in &band.members {
            w.sim_mut(id).camp = 7;
        }
        let outfit = tech::outfit(&w, &band);
        allot(&mut w, 0, &mut band, 3, outfit);
        assert!(band.cells.contains(&7));
        assert!(!band.cells.contains(&0));
        assert_eq!((band.cells.len(), pieces(&w, &band.cells), pieces(&w, &w.tribes[0].cells)), (3, 1, 1));
        assert!(band.cells.iter().all(|&c| w.land.owner[c] == 2));
        assert_eq!(pieces(&w, &[0, 1, 6, 7, 15]), 3);
    }

    #[test]
    fn a_handful_can_leave_a_hunting_band_but_stays_with_the_fields() {
        let mut w = two();
        w.activate(0);
        let f = Factions::build(&mut w);
        let few = &[1, 2, 3, 4];
        assert!(would_leave(&mut w, &f, few));
        w.land.plots[0] = 1;
        assert!(!would_leave(&mut w, &f, few));
        w.cfg.realms = false;
        assert!(would_leave(&mut w, &f, few));
        f.release(&mut w);
    }

    #[test]
    fn the_old_chief_keeps_the_province_and_it_can_take_its_name_back() {
        let mut w = two();
        w.cfg.tributaries = true;
        w.land.plots[0] = 1;
        let old = w.tribes[1].clone();
        let chief = w.tribes[0].chief.unwrap();
        w.tribes[1].pays_to = Some(tribute::Bond { to: 0, since: 0, paid: 3.0 });
        closer(&mut w, 1);
        assert!(w.tribes[0].realm.provinces.is_empty());
        w.month = 120;
        w.tribes[1].realm.court = Some((0, 0, 3.0));
        closer(&mut w, 1);
        assert!(w.tribes[1].members.is_empty());
        assert_eq!(w.stats.realms.drawn_in, 1);
        w.activate(0);
        let p = w.tribe.realm.provinces.pop().unwrap();
        assert_eq!(p.governor, old.chief);
        assert_eq!(p.customs, old.customs);
        assert!(restore(&mut w, &p, &old.members));
        w.activate(0);
        let back = w.new_tribes.pop().unwrap();
        w.settle(back);
        let back = &w.tribes[2];
        assert_eq!(back.name, old.name);
        assert_eq!(back.language.family, old.language.family);
        assert_eq!(back.members, old.members);
        assert_eq!(back.cells, old.cells);
        assert!(back.cells.iter().all(|&c| w.land.owner[c] == back.id));
        assert!(!back.members.iter().any(|&m| w.sim(m).patron == Some(chief)));
        assert_eq!(w.population().count(), 40);
    }

    #[test]
    fn strangers_owe_more_than_a_quarrel_with_the_tax_collector() {
        let resentment = |foreign: bool| {
            let mut w = two();
            w.cfg.tongues = true;
            let ruler = w.tribes[0].chief.unwrap();
            let tongue = w.sim(ruler).tongue;
            for id in w.tribes[1].members.clone() {
                w.sim_mut(id).tongue = if foreign { tongue ^ 1 } else { tongue };
            }
            province(&mut w, 0, 1, true);
            intertribal::take_in(&mut w, 1, 0, ruler, true);
            w.activate(0);
            let mut p = w.tribe.realm.provinces.pop().unwrap();
            // Keep the court here so we can measure ill will without a rising.
            w.tribe.realm.seat = Some(8);
            p.grievance = 0.0;
            assert!(!unrest(&mut w, &mut p));
            p.grievance
        };
        assert!(resentment(true) > resentment(false));
    }

    #[test]
    fn the_governor_keeps_some_of_the_dues_and_the_road_takes_its_toll() {
        let mut w = two();
        w.activate(0);
        let (chief, governor, farmer) = (0, 1, 2);
        for id in [chief, governor, farmer] {
            w.sim_mut(id).store = 0.0;
        }
        w.sim_mut(governor).traits.set(Trait::Generosity, 0.0);
        w.sim_mut(farmer).store = 12.0;
        let paid = dues(&mut w, chief, governor, &[farmer], 0.5);
        assert!(paid > 0.0 && w.sim(farmer).store >= 2.0);
        assert_eq!(w.sim(governor).store, paid * 0.5);
        assert_eq!(w.sim(chief).store, paid * 0.25);
    }

    #[test]
    fn the_largest_is_one_people_even_when_another_is_more_populous() {
        let mut w = two();
        w.tribes[0].cells.push(8);
        w.tribes[1].cells.retain(|&c| c != 8);
        w.land.owner[8] = 0;
        let family = w.tribes[0].members.split_off(10);
        w.tribes[1].members.extend(family);
        let y = year(&w);
        assert_eq!((y.land, y.people, y.pieces), (9.0 / 16.0, 0.25, 1.0));
    }
}
