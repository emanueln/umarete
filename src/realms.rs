//! How far the chief's word carries. A runner follows the same paths as a
//! trader. A governor can speak for the chief at the other end of the road,
//! but the people there may have known the governor a good deal longer.

use crate::breakaway::Way;
use crate::eras::ERAS;
use crate::genes::Trait;
use crate::land::{NO_OWNER, Outfit};
use crate::names::Language;
use crate::sim::SimId;
use crate::social::{self, Factions};
use crate::world::{ChronicleKind, Tribe, World, people, person};
use crate::{belief, culture, herds, intertribal, marriage, pantheon, statecraft, tech, trade, tribute};
use rand::Rng;

/// How many kilometres over good ground one can be away and still expect an
/// answer half as often as at the seat.
const TIMELY: f32 = 7.0;
/// Distant parcels whose affairs one court can see to without scribes, before
/// it has to leave some of them unheard.
const HEARS: f32 = 12.0;
/// What a chief has to rule with in each age, against what the rest of this
/// module takes for granted. A farming village has elders whom people heed while
/// they feel like it. Metal, stores and people to keep count come later, and
/// with them somebody to send, something to pay them with and a reason to listen.
const MEANS: [f32; ERAS] = [0.2, 0.3, 0.7, 1.1, 1.5];
/// How far a chief's word carries at most in a district that comes to go by
/// itself, and the grown people it takes.
const UNHEARD: f32 = 0.4;
const DISTRICT: usize = 14;
/// Grown people one village can hold before some would sooner live elsewhere,
/// and how often they go in a year when there are twice as many.
const VILLAGE: f32 = 50.0;
const HIVES: f32 = 0.25;
/// Yearly chance of losing touch with empty ground no word comes from.
const FORGOTTEN: f32 = 0.5;
/// Share of the grown people elsewhere who would march against a rising, and
/// of those who are subjects themselves.
const MARCHES: f32 = 0.35;
const SUBJECTS: f32 = 0.3;
/// The share of all they have in store that dues can take in a year before nothing could rankle more.
const CRUSHING: f32 = 1.0 / 3.0;
/// How much of what sets a province apart goes in a year of mild rule by a court that shares its gods, and how
/// much comes back in one when they have every reason to complain and hear nothing from the court.
const SETTLES: f32 = 0.027;
const APART: f32 = 0.03;
/// What sets a province apart below which nobody calls it one.
const ONE_PEOPLE: f32 = 0.1;

#[derive(Clone, Debug, Default)]
pub struct Realm {
    pub seat: Option<usize>,
    pub provinces: Vec<Province>,
    pub beaten_until: u32,
    /// An overlord, the start of this bond and how far the two courts have come.
    court: Option<(u32, u32, f32)>,
    /// By parcel, renewed each year and whenever the seat moves.
    reach: Vec<f32>,
    /// How many more quarrels and petitions come in from afar than one court can hear.
    strain: f32,
    /// Grain that came to the seat from the provinces at the last sailing, and since when it has
    /// been sent for (see `satraps`).
    pub(crate) fed: f32,
    pub(crate) fed_since: Option<u32>,
}

#[derive(Clone, Debug)]
pub struct Province {
    pub old: u32,
    pub name: String,
    pub cells: Vec<usize>,
    pub governor: Option<SimId>,
    /// When the governor got the post, or the ruler the province.
    since: u32,
    pub grievance: f32,
    language: Language,
    customs: culture::Customs,
    faith: u32,
    attachment: f32,
    pub(crate) stirred: f32,
    /// Grain taken for the seat since the last reckoning, for each grown person there (see `satraps`).
    pub(crate) annona: f32,
    pub(crate) service: crate::socii::Service,
}

#[derive(Clone, Debug, Default)]
pub struct Tally {
    pub drawn_in: u32,
    pub districts: u32,
    pub budded: u32,
    pub revolts: u32,
    pub restored: u32,
    /// Provinces that came to be like the rest of the realm.
    pub settled: u32,
    pub first: Option<u32>,
}

#[derive(Clone, Debug, Default)]
pub struct Year {
    pub land: f32,
    pub people: f32,
    pub pieces: f32,
    pub provinces: usize,
    pub revolts: u32,
    pub settled: u32,
}

pub(crate) fn means(world: &World, t: &Tribe) -> f32 {
    let age = if world.cfg.tech_eras { MEANS[t.era as usize] } else { 1.0 };
    age * crate::crowns::officers(world, t)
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
    let mut y = Year { revolts: world.stats.realms.revolts, settled: world.stats.realms.settled, ..Year::default() };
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
        println!("{} tributaries drawn in and {} far districts came to go by a name of their own; {} more went on as peoples of their own; {} provinces rose and {} won their freedom", t.drawn_in, t.districts, t.budded, t.revolts, t.restored);
        if w.cfg.settling_in {
            println!("{} provinces came to be like the rest of the realm", t.settled);
        }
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
    let timely = TIMELY * means(world, t).sqrt() * (1.0 + mounted + t.records);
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
            let far: f32 = t.cells.iter().map(|&c| 1.0 - reach.get(c).copied().unwrap_or(0.5)).sum();
            // An able court hears more of them (see `honors`).
            let strain = far / (HEARS * means(world, t) * (1.0 + t.records) * crate::honors::hears(world, t));
            let realm = &mut world.tribes[i].realm;
            (realm.seat, realm.reach, realm.strain) = (chosen, reach, strain);
        }
    }
}

fn reach(t: &Tribe, c: usize) -> f32 {
    let word = t.realm.reach.get(c).copied().unwrap_or(0.5);
    let word = word / (1.0 + t.realm.strain * (1.0 - word));
    if t.state.governors.iter().any(|g| g.cell == c) || t.realm.provinces.iter().any(|p| p.governor.is_some() && p.cells.contains(&c)) {
        word + 0.3 * (1.0 - word)
    } else {
        word
    }
}

/// Veterans were given land on a parcel of tribe `t`. A province with some of the ruler's people among
/// them is a little less of another people's (see `agrarian`).
pub(crate) fn settled(world: &mut World, t: usize, cell: usize) {
    if let Some(p) = world.tribes[t].realm.provinces.iter_mut().find(|p| p.cells.contains(&cell)) {
        p.grievance *= 0.97;
        p.attachment *= 0.98;
    }
}

/// How well the court hears from a parcel, 0 to 1.
pub(crate) fn word(t: &Tribe, c: usize) -> f32 {
    reach(t, c)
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
    best * means(world, t).min(1.0) * crate::crowns::claims(world, t) * (1.0 + world.tribes[b].surplus.min(1.0))
}

pub(crate) fn rooted(world: &World, t: &Tribe) -> bool {
    t.outcast.is_none() && !t.nomads && (t.cells.iter().any(|&c| world.land.plots[c] > 0 || world.land.wall[c] > 0.0)
        || world.tribe_population(t).any(|s| !s.fields.is_empty()))
}

/// A quarrel may part two networks without parting the people. Who would
/// mind the fields while the others stand watch? Who would feed them?
pub(crate) fn would_leave(world: &mut World, f: &Factions, leaders: &[usize]) -> bool {
    if crate::crowns::sooner_stay(world, f, leaders) {
        return false;
    }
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
    // Before there is much to lose by it, villages part as easily as they meet.
    let cost = 1.0 + (lost.min(2.0) + walls.min(2.0) + kin + trade as u8 as f32 + shelter) * means(world, t).min(1.0);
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

/// Hunters range over more country than they could ever call theirs. Without
/// anyone to send, ground where nobody lives, sows or prays is forgotten again,
/// the sooner the less the chief hears of it, unless they need it to eat.
fn forgotten(world: &mut World, i: usize) {
    let t = &world.tribes[i];
    let loose = 1.0 - means(world, t).min(1.0);
    if loose <= 0.0 || t.outcast.is_some() || t.realm.seat.is_none() {
        return;
    }
    let people = world.tribe_population(t).count() as f32;
    let mut far = t.cells.clone();
    far.sort_by(|&a, &b| reach(t, a).total_cmp(&reach(t, b)).then(a.cmp(&b)));
    for c in far {
        let t = &world.tribes[i];
        if t.realm.seat == Some(c) || world.land.plots[c] > 0 || world.land.wall[c] + world.land.fort[c] > 0.0 || belief::holds(world, t, c)
            || world.tribe_population(t).any(|s| s.camp == c) {
            continue;
        }
        let left: Vec<_> = t.cells.iter().copied().filter(|&x| x != c).collect();
        if people > 0.7 * intertribal::crowded_at(t) * world.land.capacity_of(&left) || pieces(world, &left) > pieces(world, &t.cells) {
            continue;
        }
        let chance = FORGOTTEN * loose * (1.0 - reach(t, c)).powi(2);
        if world.realms_rng.gen_bool(chance as f64) {
            world.tribes[i].cells = left;
            world.land.owner[c] = NO_OWNER;
        }
    }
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
        attachment: 1.0, stirred: 0.0, since: world.month, service: Default::default(), annona: 0.0,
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
    let guards = (world.sim(crate::household::owner(world, chief)).store / 4.0).clamp(0.0, 1.0);
    let already = t.realm.court.filter(|&(id, since, _)| id == lord.id && since == bond.since).map_or(0.0, |x| x.2);
    let progress = already + means(world, lord).min(1.0) * word * relies * (0.4 + trust + guards + kin as u8 as f32) / 12.0;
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
        s.rank + s.t(Trait::Loyalty) / 100.0 + if world.tribe.state.governors.iter().any(|g| g.who == id) { 1.0 } else { 0.0 } + crate::gentry::fit(world, id)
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
    let pay = (world.sim(crate::household::owner(world, chief)).store.max(0.0) / guards.len().max(1) as f32).min(0.5);
    world.sim_mut(crate::household::owner(world, chief)).store -= pay * guards.len() as f32;
    for &id in &guards {
        crate::household::put(world, id, pay);
    }
    guards.len() as f32 * pay * (1.0 + word)
}

/// A governor takes a share of the surplus. Some stays with the governor,
/// and more is eaten on the road when the court is far away.
pub(crate) fn dues(world: &mut World, chief: SimId, governor: SimId, locals: &[SimId], word: f32) -> f32 {
    let rate = 0.18 * statecraft::dues(world) * (1.5 - world.sim(chief).t(Trait::Generosity) / 100.0);
    // What comes of it at the seat, with a steward there to see to it (see `honors`).
    let arrives = crate::honors::arrives(world, word);
    let (mut paid, mut assessed) = (0.0, 0.0);
    for &id in locals {
        if id == governor || id == chief || crate::temple_politics::exempt(world, id) || crate::alliances::exempt(world, id) {
            continue;
        }
        let s = world.sim_mut(id);
        let tax = (s.store - 2.0).max(0.0) * rate;
        let grain = (s.grain - 2.0).max(0.0) * rate;
        let seed = s.seed;
        s.store -= tax;
        s.grain -= grain;
        crate::living::spent_food(world, id, tax, grain, "went in taxes");
        if grain > 0.0 {
            crate::farm::add_grain(world.sim_mut(chief), grain * arrives, seed);
        }
        paid += tax;
        assessed += tax + grain;
    }
    let kept = paid * 0.5 * (1.0 - world.sim(governor).t(Trait::Generosity) / 100.0);
    let kept = if crate::satraps::on(world) {
        let usual = 0.5 * (1.0 - world.sim(governor).t(Trait::Generosity) / 100.0);
        kept + crate::satraps::holds_back(world, governor, word, usual, paid)
    } else {
        kept
    };
    crate::household::put(world, governor, kept);
    let home = crate::honors::skimmed(world, (paid - kept) * arrives);
    crate::household::put(world, chief, home);
    assessed / locals.len().max(1) as f32
}

/// Once a year, while the tribe is active. Those in the same camp as the
/// ruler have no need to wait for a governor or a collector.
pub(crate) fn unrest(world: &mut World, p: &mut Province, others: &[Vec<usize>]) -> bool {
    let mut locals: Vec<_> = world.tribe_population(&world.tribe).filter(|s| s.alive && s.is_adult() && p.cells.contains(&s.camp)).map(|s| s.id).collect();
    if p.governor.is_none_or(|g| !locals.contains(&g)) && let Some(c) = world.tribe.chief && let Some(heir) = crate::peerage::heir(world, c, &p.cells) {
        if !locals.contains(&heir) {
            world.sim_mut(heir).camp = p.cells[0];
            locals.push(heir);
        }
        p.governor = Some(heir);
        p.since = world.month;
    }
    let n = locals.len() as f32;
    let last = p.governor;
    p.governor = governor(world, p, &locals);
    if last != p.governor {
        p.since = world.month;
    }
    let Some(g) = p.governor else { return false };
    let chief = world.tribe.chief;
    if last == p.governor && let Some(c) = chief {
        crate::peerage::grant(world, c, crate::statecraft::Governor { who: g, cell: world.sim(g).camp, since: p.since }, 12);
    }
    let home = world.tribe.realm.seat;
    let cell = world.sim(g).camp;
    let direct = reach(&world.tribe, cell);
    let word = direct + (1.0 - direct) * 0.5 * world.sim(g).t(Trait::Loyalty) / 100.0;
    let near = home.is_some_and(|c| p.cells.contains(&c));
    // What the payers had before, to judge the dues by.
    let had = if world.cfg.fair_dues { locals.iter().filter(|&&id| id != g && Some(id) != chief).map(|&id| world.sim(id)).map(|s| s.store.max(0.0) + s.grain.max(0.0)).sum::<f32>() } else { 0.0 };
    let sent = if crate::satraps::on(world) { p.annona } else { 0.0 };
    let soldiers = crate::socii::terms(world, p, &locals, g, word, near);
    let (paid, guard) = match chief {
        Some(c) if !near && soldiers => (0.0, garrison(world, c, &locals, word)),
        Some(c) if !near => (dues(world, c, g, &locals, word), garrison(world, c, &locals, word)),
        _ => (0.0, 0.0),
    };
    let paid = if crate::satraps::on(world) {
        if !near && let Some(c) = chief {
            crate::satraps::keeps_table(world, g, c, &locals);
        }
        paid + std::mem::take(&mut p.annona)
    } else {
        paid
    };
    let paid = if world.cfg.fair_dues { burden_of(paid * n, had + sent * n) } else { paid.min(1.0) };
    let paid = paid + std::mem::take(&mut p.service.burden);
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
    let equal = world.cfg.enfranchisement && p.service.equal;
    let strangers = if equal { 0.2 * strangers } else { strangers };
    let burden = 0.22 * harsh + 0.25 * paid + 0.32 * (1.0 - word);
    let ease = (1.0 - harsh) * (0.2 + share + 2.0 * wed);
    // Those the court seldom hears from come to think of themselves as another people.
    p.attachment = if world.cfg.settling_in {
        // Not hearing from it is no reason to those who have nothing to complain of.
        (p.attachment * (1.0 - SETTLES * ease) + APART * (1.0 - word) * p.grievance.clamp(0.0, 1.0) * (1.0 - p.attachment)).clamp(0.0, 1.0)
    } else {
        (p.attachment * (1.0 - 0.012 * ease) + 0.03 * (1.0 - word) * (1.0 - p.attachment)).clamp(0.0, 1.0)
    };
    if equal { p.attachment *= 0.94; }
    p.grievance += 0.22 * ((strangers * p.attachment + burden - 0.22 * ease).clamp(0.0, 1.5) - p.grievance);
    if near || n < 8.0 || crate::living::is(world, g) {
        return false;
    }

    let weak = ruler.is_none_or(|r| !r.is_adult() || world.month < world.tribe.chief_since + 24 || world.tribe.replaced.is_some());
    let beaten = world.month < world.tribe.realm.beaten_until;
    let empty = ruler.is_none_or(|r| world.sim(crate::household::owner(world, r.id)).store < 1.0);
    let crisis = 0.12 + weak as u8 as f32 + beaten as u8 as f32 + 0.45 * empty as u8 as f32 + 2.0 * hungry;
    let who = world.sim(g);
    let drive = who.t(Trait::Ambition) / 100.0 * (1.25 - who.t(Trait::Loyalty) / 100.0);
    let drive = crate::peerage::resentment(world, g, drive as f64) as f32;
    if crate::satraps::on(world) && let Some(c) = chief {
        let bad = weak || beaten || empty || hungry > 0.25;
        if crate::satraps::marches(world, g, c, &locals, drive, bad, &p.name) {
            return false;
        }
    }
    let subject = |c: usize| others.iter().any(|cells| cells.contains(&c));
    let help: f32 = world.tribe_population(&world.tribe).filter(|s| s.is_adult() && !p.cells.contains(&s.camp)).map(|s| if subject(s.camp) { SUBJECTS } else { 1.0 }).sum();
    let odds = if crate::satraps::on(world) {
        let rising = n + crate::satraps::behind(world, g, chief, &locals);
        rising / (rising + guard * 4.0 + MARCHES * word * help / crisis.max(0.5))
    } else {
        n / (n + guard * 4.0 + MARCHES * word * help / crisis.max(0.5))
    };
    let chance = p.grievance.powi(2) * (0.4 + drive) * (0.4 * crisis + p.stirred) * (0.35 + odds);
    p.stirred *= 0.5;
    if !world.realms_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
        return false;
    }
    // A large people fights over it for longer than a day, and over one thing at a time (see `breakaway`).
    let way = crate::breakaway::province(world, &p.name, g, &locals);
    if way == Way::Barred {
        return false;
    }
    world.stats.realms.revolts += 1;
    if way == Way::War {
        return false;
    }
    let won = world.realms_rng.gen_bool(odds as f64) && part_with(world, p, &locals);
    world.stats.realms.restored += won as u32;
    let id = world.tribe.id;
    let end = if won { "and cast off their rule" } else { "but the governor could not hold the land" };
    let text = format!("{} led {} against the {} {end}", person(g), if p.old == id { format!("the district of {}", p.name) } else { format!("the {}", people(p.old)) }, people(id));
    world.chronicle(ChronicleKind::War, 3, id, text);
    if !won {
        p.grievance *= 0.5;
        p.governor = None;
    }
    won
}

/// A province of the active tribe has won its way out, and goes with its own land and under its own name, if it is still there.
pub(crate) fn goes_home(world: &mut World, name: &str) -> bool {
    let Some(i) = world.tribe.realm.provinces.iter().position(|p| p.name == name) else { return false };
    let p = world.tribe.realm.provinces.remove(i);
    let locals: Vec<SimId> = world.tribe_population(&world.tribe).filter(|s| s.alive && s.is_adult() && p.cells.contains(&s.camp)).map(|s| s.id).collect();
    if locals.len() >= 8 && part_with(world, &p, &locals) {
        world.stats.realms.restored += 1;
        return true;
    }
    world.tribe.realm.provinces.insert(i, p);
    false
}

/// A province of the active tribe rose and was beaten.
pub(crate) fn beaten_down(world: &mut World, name: &str) {
    if let Some(p) = world.tribe.realm.provinces.iter_mut().find(|p| p.name == name) {
        p.grievance *= 0.5;
        p.governor = None;
    }
}

fn part_with(world: &mut World, p: &Province, locals: &[SimId]) -> bool {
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
    t.sharing = world.tribe.sharing;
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
    true
}

/// How heavy dues are, 0 to 1, by the share they are of what people had.
fn burden_of(paid: f32, had: f32) -> f32 {
    if had > 0.0 { (paid / had / CRUSHING).clamp(0.0, 1.0) } else { 0.0 }
}

/// A province has come to be like the rest of the realm. A district far from the seat never was much else.
fn settles(world: &mut World, p: &Province) {
    world.stats.realms.settled += 1;
    let id = world.tribe.id;
    if p.old != id {
        world.chronicle(ChronicleKind::Tribe, 2, id, format!("Nobody could say any more who among the {} had once been one of the {}", people(id), people(p.old)));
    }
}

fn provinces(world: &mut World) {
    crate::socii::petitions(world);
    let mut lands = std::mem::take(&mut world.tribe.realm.provinces);
    let mut news = Vec::new();
    let all: Vec<_> = lands.iter().map(|p| p.cells.clone()).collect();
    lands.retain_mut(|p| {
        let before = world.stats.realms.revolts;
        let others: Vec<_> = all.iter().filter(|c| **c != p.cells).cloned().collect();
        let won = unrest(world, p, &others);
        if world.stats.realms.revolts != before {
            news.push((p.name.clone(), p.language.family, p.faith, won));
        }
        if world.cfg.settling_in && !won && p.attachment <= ONE_PEOPLE {
            settles(world, p);
        }
        !won && p.attachment > ONE_PEOPLE
    });
    for p in &mut lands {
        for &(ref name, language, faith, won) in &news {
            if *name != p.name && (language == p.language.family || faith != 0 && faith == p.faith) {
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

/// An overcrowded village can spill into open country. Separate camps
/// already have room of their own, and a settled border offers nowhere to go.
/// Reachable open land gates the split; `allot` still picks the parcels taken.
fn crowded_frontier(world: &World, t: &Tribe) -> Option<(usize, usize)> {
    let mut adults = vec![0; world.land.len()];
    for s in world.tribe_population(t).filter(|s| s.is_adult()) {
        if let Some(n) = adults.get_mut(s.camp) {
            *n += 1;
        }
    }
    let outfit = tech::outfit(world, t);
    t.cells.iter().copied()
        .filter(|&c| adults[c] as f32 > VILLAGE && !world.land.open_frontier(&[c], outfit).is_empty())
        .max_by_key(|&c| (adults[c], std::cmp::Reverse(c)))
        .map(|c| (c, adults[c]))
}

/// A village can only get so large on everyone knowing everyone. Past that some
/// of its households look for ground of their own while they are still on good
/// terms, unless there is a chief with the means to settle what comes up.
fn hive(world: &mut World) -> Option<u32> {
    let t = &world.tribe;
    let loose = 1.0 - means(world, t).min(1.0);
    if loose <= 0.0 || !rooted(world, t) {
        return None;
    }
    let (crowded, grown) = if world.cfg.village_frontier && world.cfg.camps {
        let (cell, count) = crowded_frontier(world, t)?;
        (Some(cell), count)
    } else if world.cfg.village_frontier && world.land.open_frontier(&t.cells, tech::outfit(world, t)).is_empty() {
        return None;
    } else {
        (None, world.tribe_population(t).filter(|s| s.is_adult()).count())
    };
    let press = (grown as f32 / VILLAGE - 1.0).clamp(0.0, 3.0);
    if press <= 0.0 || !world.realms_rng.gen_bool((HIVES * loose * press) as f64) {
        return None;
    }
    let f = Factions::build(world);
    let ruling = world.tribe.chief.and_then(|c| f.pos_of(c)).map(|c| f.root[c] as usize);
    let mut heads: Vec<usize> = (0..f.len()).filter(|&i| f.root[i] as usize == i && Some(i) != ruling
        && crowded.is_none_or(|c| world.sim(f.adults[i]).camp == c)).collect();
    if heads.is_empty() {
        return None;
    }
    let first = heads[crate::maths::pick(&mut world.realms_rng, heads.len())];
    // Kin and neighbours of whoever speaks for them go along first.
    let (who, camp) = (f.adults[first], world.sim(f.adults[first]).camp);
    let kin = social::kin_of(world, who);
    heads.retain(|&h| h != first);
    heads.sort_by_key(|&h| (!kin.contains(&f.adults[h]), world.sim(f.adults[h]).camp != camp, f.adults[h]));
    let mut going = vec![first];
    for h in heads {
        if social::split_adult_counts(world, &f, &going).0 * 3 >= grown {
            break;
        }
        going.push(h);
    }
    let (leave, stay) = social::split_adult_counts(world, &f, &going);
    if leave < DISTRICT || stay < DISTRICT {
        return None;
    }
    for &h in &going[1..] {
        social::change_patron(world, f.adults[h], Some(who));
    }
    let new = world.next_tribe_id;
    social::split(world, &f, &going);
    world.stats.realms.budded += 1;
    Some(new)
}

/// Where the chief's word hardly comes, people settle their own affairs. In time
/// the largest camp there has a name for the country round it, and somebody who
/// speaks for it. While chiefs have little to hold people with, such a camp more
/// often goes on as a people of its own, and nobody thinks the worse of it.
/// Returns that people.
fn district(world: &mut World) -> Option<u32> {
    let t = &world.tribe;
    if t.realm.seat.is_none() || !rooted(world, t) {
        return None;
    }
    let apart: Vec<usize> = t.cells.iter().copied().filter(|&c| t.realm.seat != Some(c) && reach(t, c) < UNHEARD && !t.realm.provinces.iter().any(|p| p.cells.contains(&c))).collect();
    let grown = |cells: &[usize]| world.tribe_population(t).filter(|s| s.is_adult() && cells.contains(&s.camp)).count();
    let first = apart.iter().copied().max_by_key(|&c| (grown(&[c]), std::cmp::Reverse(c)))?;
    // Only those who live nearer to it than to anyone else that is heard.
    let cells: Vec<usize> = connected(world, first, &apart).into_iter().filter(|&c| world.land.distance(first, c) <= 2).collect();
    if grown(&cells) < DISTRICT {
        return None;
    }
    let means = means(world, t).min(1.0);
    let parts = (1.0 - means) * (1.0 - reach(t, first));
    let (language, customs, faith, id) = (t.language.clone(), t.customs, t.faith, t.id);
    let name = language.tribe_name(&mut world.realms_rng);
    let p = Province { old: id, name, cells, governor: None, since: world.month, grievance: 0.1, language, customs, faith, attachment: 0.15, stirred: 0.0, service: Default::default(), annona: 0.0 };
    if world.realms_rng.gen_bool(parts as f64) {
        let locals: Vec<_> = world.tribe_population(&world.tribe).filter(|s| s.is_adult() && p.cells.contains(&s.camp)).map(|s| s.id).collect();
        let new = world.next_tribe_id;
        if part_with(world, &p, &locals) {
            world.stats.realms.budded += 1;
            world.chronicle(ChronicleKind::Tribe, 1, id, format!("The far camps of the {} no longer sent to their chief about anything, and went on as the {}", people(id), people(new)));
            return Some(new);
        }
        return None;
    }
    if !world.realms_rng.gen_bool(means as f64) {
        return None;
    }
    world.stats.realms.districts += 1;
    let name = &p.name;
    world.chronicle(ChronicleKind::Tribe, 0, id, format!("The far camps of the {} seldom heard from their chief, and called their country {name}", people(id)));
    world.tribe.realm.provinces.push(p);
    None
}

pub(crate) fn month(world: &mut World) {
    if !world.cfg.realms {
        return;
    }
    let year = (world.month + 1).is_multiple_of(12);
    for i in 0..world.tribes.len() {
        if year {
            outlying(world, i);
            forgotten(world, i);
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
        let mut friends = Vec::new();
        for i in 0..world.tribes.len() {
            if world.tribes[i].realm.seat.is_some() && !world.tribes[i].members.is_empty() {
                world.activate(i);
                friends.extend(district(world).or_else(|| hive(world)));
                provinces(world);
                world.activate(i);
            }
        }
        for t in std::mem::take(&mut world.new_tribes) {
            let (id, from) = (t.id, t.founding.unwrap().0);
            world.settle(t);
            world.shift_relation(id, from, if friends.contains(&id) { 0.3 } else { -0.8 });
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
    use crate::eras::Era;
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
    fn whoever_is_played_does_not_take_a_province_out_of_the_realm() {
        let mut w = two();
        let ruler = w.tribes[0].chief.unwrap();
        let governor = w.tribes[1].chief.unwrap();
        province(&mut w, 0, 1, true);
        intertribal::take_in(&mut w, 1, 0, ruler, true);
        crate::living::act(&mut w, crate::god::Act::Live(Some(governor))).unwrap();
        w.activate(0);
        let mut p = w.tribe.realm.provinces.pop().unwrap();
        p.stirred = 100.0;
        p.grievance = 1.0;
        unrest(&mut w, &mut p, &[]);
        assert_eq!(p.governor, Some(governor));
        assert_eq!(w.stats.realms.revolts, 0);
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
    fn a_province_of_a_large_people_fights_its_way_home_even_while_others_are_tired_of_war() {
        let (mut home, mut held) = (0, 0);
        for seed in 0..40 {
            let cfg = Config { realms: true, camps: true, civil_war: true, breakaway_wars: true, crowns: true, tributaries: true, founding_tribes: 2, starting_population: 200, across_km: 32.0, ..Config::bare() };
            let mut w = World::new(cfg, 17);
            for i in 0..2 {
                let home = i * 8;
                w.tribes[i].cells = (home..home + 8).collect();
                w.land.owner[home..home + 8].fill(i as u32);
                w.tribes[i].chief = Some(w.tribes[i].members[0]);
                for id in w.tribes[i].members.clone() {
                    (w.sim_mut(id).camp, w.sim_mut(id).age) = (home, 300);
                }
            }
            seats(&mut w);
            w.land.plots[0] = 1;
            let old = w.tribes[1].clone();
            w.month = 120;
            w.tribes[1].pays_to = Some(tribute::Bond { to: 0, since: 0, paid: 3.0 });
            w.tribes[1].realm.court = Some((0, 0, 3.0));
            closer(&mut w, 1);
            assert!(w.tribes[1].members.is_empty());
            let chief = w.tribes[0].chief.unwrap();
            for id in w.tribes[0].members.clone() {
                if id != chief && !old.members.contains(&id) {
                    w.sim_mut(id).patron = Some(chief);
                }
            }
            w.activate(0);
            (w.breakaway_rng, w.civil_rng) = (rand::SeedableRng::seed_from_u64(seed), rand::SeedableRng::seed_from_u64(seed));
            w.tribe.war_weary = w.month + 60;
            let (name, governor) = (old.name.clone(), old.chief.unwrap());
            if crate::breakaway::province(&mut w, &name, governor, &old.members) != Way::War || w.tribe.civil_war.is_none() {
                continue;
            }
            assert_eq!(crate::breakaway::province(&mut w, &name, governor, &old.members), Way::Barred, "one war at a time");
            while w.tribe.civil_war.is_some() {
                w.month += 1;
                crate::civil::month(&mut w);
            }
            if let Some(t) = w.new_tribes.pop() {
                assert_eq!((t.name, t.cells), (old.name, old.cells), "as the people it was");
                assert!(w.tribe.realm.provinces.is_empty());
                home += 1;
            } else {
                assert_eq!(w.tribe.realm.provinces.len(), 1);
                held += 1;
            }
        }
        assert!(home > 2 && held > 2, "{home} {held}");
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
        w.cfg.household_stores = true;
        w.tribe.sharing = crate::politics::Policy::KinFirst;
        for (cell, food) in [(1, 2.0), (8, 5.0)] {
            w.tribe.granaries.insert(cell, crate::granary::Granary { keeper: chief, food, by_need: true });
        }
        let p = w.tribe.realm.provinces.pop().unwrap();
        assert_eq!(p.governor, old.chief);
        assert_eq!(p.customs, old.customs);
        assert!(part_with(&mut w, &p, &old.members));
        w.activate(0);
        let back = w.new_tribes.pop().unwrap();
        w.settle(back);
        let back = &w.tribes[2];
        assert_eq!(back.name, old.name);
        assert_eq!(back.language.family, old.language.family);
        assert_eq!(back.members, old.members);
        assert_eq!(back.cells, old.cells);
        assert_eq!(back.sharing, crate::politics::Policy::KinFirst);
        let food = |t: usize| w.tribes[t].granaries.iter().map(|(&c, g)| (c, g.food)).collect::<Vec<_>>();
        assert_eq!((food(0), food(2)), (vec![(1, 2.0)], vec![(8, 5.0)]), "granaries go with the ground");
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
            assert!(!unrest(&mut w, &mut p, &[]));
            p.grievance
        };
        assert!(resentment(true) > resentment(false));
    }

    /// A province of tribe 0 that was tribe 1, the active tribe being its ruler's, and somebody who has as much as asked.
    fn ruled(each: f32) -> (World, Province) {
        let mut w = two();
        let ruler = w.tribes[0].chief.unwrap();
        province(&mut w, 0, 1, true);
        intertribal::take_in(&mut w, 1, 0, ruler, true);
        w.activate(0);
        w.tribe.realm.seat = Some(0);
        w.tribe.customs[culture::HARSHNESS] = 0.2;
        let p = w.tribe.realm.provinces.pop().unwrap();
        for id in w.tribe.members.clone() {
            w.sim_mut(id).store = each;
        }
        (w, p)
    }

    #[test]
    fn dues_are_judged_by_what_there_is_to_pay_them_with() {
        assert_eq!((burden_of(0.0, 0.0), burden_of(1.0, 3.0), burden_of(3.0, 3.0)), (0.0, 1.0, 1.0));
        assert!((burden_of(1.0, 30.0) - 0.1).abs() < 1e-6);
        let anger = |fair: bool| {
            let (mut w, mut p) = ruled(40.0);
            w.cfg.fair_dues = fair;
            p.grievance = 0.0;
            unrest(&mut w, &mut p, &[]);
            p.grievance
        };
        assert!(anger(true) < anger(false), "a tenth of plenty is no ruin");
    }

    #[test]
    fn mild_rule_makes_one_people_and_harsh_rule_does_not() {
        let years = |on: bool, harsh: f32, word: f32| {
            let (mut w, mut p) = ruled(3.0);
            w.cfg.settling_in = on;
            w.cfg.fair_dues = on;
            w.tribe.customs[culture::HARSHNESS] = harsh;
            w.tribe.realm.reach = vec![word; w.land.len()];
            (0..200).find(|_| {
                w.tribe.realm.seat = Some(8); // Nobody rises where the court is.
                unrest(&mut w, &mut p, &[]);
                p.attachment <= ONE_PEOPLE
            })
        };
        let mild = years(true, 0.2, 0.6).unwrap();
        assert!((40..150).contains(&mild), "{mild}");
        assert_eq!(years(true, 1.0, 0.1), None);
        assert_eq!(years(false, 0.2, 0.6), None);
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

    fn crowd(w: &mut World) {
        for _ in 0..3 {
            let more: Vec<_> = w.tribes[0].members.iter().map(|&id| w.sim(id).clone()).collect();
            for mut s in more {
                s.id = w.sims.len() as SimId;
                w.tribes[0].members.push(s.id);
                w.sims.push(s);
            }
        }
    }

    #[test]
    fn peaceful_village_splits_need_local_crowding_and_open_land() {
        let setup = |open_one| {
            let mut w = two();
            w.cfg.tech_eras = true;
            w.cfg.village_frontier = true;
            w.tribes[0].era = Era::Neolithic;
            w.land.plots[0] = 1;
            crowd(&mut w);
            w.activate(0);
            if open_one {
                let open = w.land.neighbours(0).into_iter().next().unwrap();
                w.land.owner[open] = NO_OWNER;
                w.tribe.cells.retain(|&c| c != open);
            }
            w
        };

        let mut closed = setup(false);
        assert!(crowded_frontier(&closed, &closed.tribe).is_none(), "every parcel is held");
        let rng = closed.realms_rng.clone();
        assert!(hive(&mut closed).is_none(), "no split when every parcel is held");
        assert_eq!(closed.realms_rng, rng, "closed frontier draws nothing");

        let mut open = setup(true);
        assert_eq!(crowded_frontier(&open, &open.tribe).map(|(c, _)| c), Some(0));
        assert!((0..200).any(|_| hive(&mut open).is_some()), "a crowded village beside open land splits peacefully");

        let mut spread = setup(true);
        let cells = spread.tribe.cells.clone();
        for (i, id) in spread.tribe.members.clone().into_iter().enumerate() {
            spread.sim_mut(id).camp = cells[i % cells.len()];
        }
        assert!(crowded_frontier(&spread, &spread.tribe).is_none(), "several small camps do not make a crowded village");
        let rng = spread.realms_rng.clone();
        assert!(hive(&mut spread).is_none(), "no split across several small camps");
        assert_eq!(spread.realms_rng, rng, "uncrowded camps draw nothing");
        spread.cfg.village_frontier = false;
        assert!((0..200).any(|_| hive(&mut spread).is_some()), "the old rule counts all adults together");

        let mut no_camps = setup(false);
        no_camps.cfg.camps = false;
        let rng = no_camps.realms_rng.clone();
        assert!(hive(&mut no_camps).is_none(), "no split with --no-camps and no open land");
        assert_eq!(no_camps.realms_rng, rng, "closed frontier under --no-camps draws nothing");
        let free = no_camps.land.neighbours(0).into_iter().next().unwrap();
        no_camps.land.owner[free] = NO_OWNER;
        no_camps.tribe.cells.retain(|&c| c != free);
        assert!((0..200).any(|_| hive(&mut no_camps).is_some()), "--no-camps splits once open land exists");
    }

    #[test]
    fn a_village_parts_and_forgets_empty_ground_until_its_chief_has_means() {
        let end = |era| {
            let mut w = two();
            w.cfg.tech_eras = true;
            w.land.plots[0] = 1;
            for t in &mut w.tribes {
                t.era = era;
            }
            crowd(&mut w);
            seats(&mut w);
            w.activate(0);
            let parted = (0..200).any(|_| hive(&mut w).is_some());
            w.activate(0);
            for _ in 0..30 {
                forgotten(&mut w, 1);
            }
            (parted, w.tribes[1].cells.len())
        };
        let (parted, kept) = end(Era::Neolithic);
        assert!(parted && kept < 8);
        assert_eq!(end(Era::Bronze), (false, 8));
    }
}
