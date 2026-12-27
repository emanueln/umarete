//! Marriages are not all happy, and a child's father is not always who he thinks he is.
//!
//! Everyone is born with some measure of **fidelity**. Those with little of it, and much
//! libido, look past their husband or wife now and then. Two grown people who take to
//! each other start an affair, which goes on until it cools or comes out. A married
//! woman's lover may father her child (`Sim::sire`), while her husband takes it for his
//! own (`Sim::father`), feeds it and leaves it what he has.
//!
//! It comes out when somebody sees and doesn't keep it to themself. Whoever was wronged
//! holds it against both, may take the other one to whoever judges them, and may end the
//! marriage. A husband who has been deceived looks at the children again. The more he
//! cares for his own kin, the readier he is to disown one he doubts, rightly or not. So a
//! chief who puts kin first is hit hardest. Jealous people see affairs where there
//! are none.

use crate::camp;
use crate::crime::{self, Deed, Verdict};
use crate::culture;
use crate::genes::{self, Gene, Trait};
use crate::kidnap;
use crate::life;
use crate::marriage;
use crate::maths;
use crate::sim::{Sim, SimId};
use crate::social;
use crate::vice;
use crate::violence::{self, Cause};
use crate::world::{ChronicleKind, World, people, person};
use rand::Rng;
use rand::seq::SliceRandom;

/// Monthly chance that someone married with no fidelity and the most libido looks
/// around. The less faithful by more than their share: it goes with the square.
const LOOKS: f32 = 0.13;
/// How readily someone unmarried agrees, next to the least faithful of the married.
const FREE: f32 = 0.6;
/// How much a man's standing adds to how readily he is taken up on it.
const STANDING: f32 = 0.5;
/// Monthly chance that an affair cools, for the most faithful, and how much less for the
/// least.
const COOLS: f32 = 0.08;
const LASTS: f32 = 0.6;
/// Share of a married woman's children conceived during an affair that are her lover's.
const HIS: f32 = 0.55;
/// How much less often lovers are together than husband and wife.
const APART: f32 = 0.4;
/// Monthly chance that somebody sees lovers together, by how likely anything is seen.
const SEEN: f32 = 0.13;
/// How much a wife minds that her husband strays where custom lets him have others.
const CUSTOMARY: f32 = 0.7;
/// Monthly chance that the most jealous sees an affair where there is none.
const JEALOUS: f32 = 0.0012;
/// What the wronged hold against a rival and against their own husband or wife, before
/// and after justice was denied.
const RIVAL: f32 = 0.5;
const STRAYED: f32 = 0.4;
const DENIED: f32 = 0.7;
/// How readily the wronged go to whoever judges, for the least generous.
const ACCUSES: f32 = 0.3;
/// How bad a name it gives someone, tried or not.
const SCANDAL: f32 = 0.1;
/// Chance that the most generous forgive, on top of what anybody does, and what small
/// children add to it.
const FORGIVES: f32 = 0.45;
const GENEROUS: f32 = 0.4;
const FOR_THE_CHILDREN: f32 = 0.2;
/// Monthly chance that a marriage with nobody to raise ends of itself, for two people
/// with no fidelity at all.
const DRIFTS: f32 = 0.02;
/// How sure a deceived husband is that a child is not his: any of hers, one conceived
/// during the affair, and what it adds if the child looks like somebody else.
const DOUBT: f32 = 0.03;
const DURING: f32 = 0.5;
const LOOKS_LIKE: f32 = 0.35;
/// Age by which children look like their father, in months, and the chance that someone
/// points out that one does not.
const RESEMBLES: u32 = 5 * 12;
const REMARKED: f64 = 0.06;
/// Share of his doubt that a man acts on who cares nothing for kin.
const INDIFFERENT: f32 = 0.2;

/// What came of it, over a run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    pub begun: u32,
    /// Affairs that were seen and kept quiet, that came out, and that two people were
    /// only suspected of.
    pub hushed: u32,
    pub out: u32,
    pub imagined: u32,
    /// How often somebody was brought before a judge, found guilty, and found guilty of
    /// nothing; and how often nobody could judge.
    pub tried: u32,
    pub guilty: u32,
    pub wronged: u32,
    pub no_judge: u32,
    /// Marriages that ended over it, that ended by themselves, and lovers who married.
    pub left: u32,
    pub drifted: u32,
    pub wed: u32,
    /// Children conceived by married women, and those of them by a lover.
    pub conceived: u32,
    pub by_lover: u32,
    /// Children disowned who were another's, and who were the man's own.
    pub disowned: u32,
    pub disowned_own: u32,
    /// Those disowned by chiefs.
    pub by_chiefs: u32,
}

/// How ready someone is to stray, 0 to 1.
fn strays(s: &Sim) -> f32 {
    let faithless = 1.0 - s.makeup.of(Gene::Fidelity) / 100.0;
    faithless * faithless * (0.25 + 0.75 * s.t(Trait::Libido).clamp(0.0, 100.0) / 100.0)
}

/// Someone whose company is their own to give.
fn could(world: &World, id: SimId) -> bool {
    let s = world.sim(id);
    s.alive
        && vice::of_age(s)
        && s.tribe == world.tribe.id
        && s.bond.is_none()
        && s.concubine_of.is_none()
        && !s.is_bound(world.month)
        && !s.is_grieving(world.month)
        && !kidnap::held(world, id)
        && !crate::living::is(world, id)
}

/// Whether two people are too close for it, or married already.
fn too_close(world: &World, a: SimId, b: SimId) -> bool {
    let (x, y) = (world.sim(a), world.sim(b));
    let by_blood = |s: &Sim, t: &Sim| s.sire == Some(t.id) || s.sire.is_some() && s.sire == t.sire || s.father.is_some() && s.father == t.father;
    marriage::married(x, b) || social::close_kin(x, y) || by_blood(x, y) || by_blood(y, x)
}

fn is_married(s: &Sim) -> bool {
    s.partner.is_some()
}

/// A month of it in the active tribe.
pub(crate) fn month(world: &mut World) {
    if !world.cfg.affairs {
        return;
    }
    let mut grown: Vec<SimId> = world.tribe.members.iter().copied().filter(|&id| world.sim(id).alive && world.sim(id).is_adult()).collect();
    grown.sort_unstable();
    for &id in &grown {
        go_on(world, &grown, id);
    }
    for &id in &grown {
        look_around(world, &grown, id);
    }
    for &id in &grown {
        suspect(world, &grown, id);
    }
    drift_apart(world, &grown);
    resemblances(world, &grown);
}

fn part(world: &mut World, a: SimId, b: SimId) {
    for (x, y) in [(a, b), (b, a)] {
        if world.sim(x).lover.is_some_and(|l| l.0 == y) {
            world.sim_mut(x).lover = None;
        }
    }
}

/// How an affair goes on, told from the woman's side, so that each is looked at once.
fn go_on(world: &mut World, grown: &[SimId], woman: SimId) {
    let Some((man, since)) = world.sim(woman).lover else { return };
    if !world.sim(woman).is_female() {
        // His end of one that she has no part in any more.
        if world.sim(man).lover.is_none_or(|l| l.0 != woman) {
            world.sim_mut(woman).lover = None;
        }
        return;
    }
    if !could(world, woman) || !could(world, man) || world.sim(man).lover.is_none_or(|l| l.0 != woman) || marriage::married(world.sim(man), woman) {
        part(world, woman, man);
        return;
    }
    if !is_married(world.sim(woman)) {
        if !is_married(world.sim(man)) {
            wed(world, man, woman);
            return;
        }
        let chance = APART * life::chance_by(world, woman, man);
        if world.affairs_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
            life::conceive(world, woman, man, false);
        }
    }
    let near: Vec<SimId> = grown
        .iter()
        .copied()
        .filter(|&x| x != man && x != woman && world.sim(x).alive && (camp::same(world, x, woman) || camp::same(world, x, man)))
        .collect();
    let seen = SEEN * crime::seen_chance(world);
    if let Some(&witness) = near.choose(&mut world.affairs_rng).filter(|_| !near.is_empty())
        && world.affairs_rng.gen_bool(seen.clamp(0.0, 1.0) as f64)
    {
        let own = marriage::married(world.sim(witness), woman) || marriage::married(world.sim(witness), man);
        let hush = crime::hush_chance(world, witness, man).max(crime::hush_chance(world, witness, woman));
        if !own && world.affairs_rng.gen_bool(hush.clamp(0.0, 1.0) as f64) {
            world.stats.affairs.hushed += 1;
        } else {
            comes_out(world, woman, man, since);
            return;
        }
    }
    let faith = 0.5 * (world.sim(woman).makeup.of(Gene::Fidelity) + world.sim(man).makeup.of(Gene::Fidelity)) / 100.0;
    if world.affairs_rng.gen_bool((COOLS * (1.0 - LASTS * (1.0 - faith))).clamp(0.0, 1.0) as f64) {
        part(world, woman, man);
    }
}

/// Lovers who are both free now marry, and he takes the children he has with her.
fn wed(world: &mut World, man: SimId, woman: SimId) {
    if crate::living::is(world, man) || crate::living::is(world, woman) {
        return;
    }
    part(world, woman, man);
    marriage::marry(world, man, woman);
    social::marriage_alliance(world, man, woman);
    world.stats.affairs.wed += 1;
    for c in world.sim(woman).children.clone() {
        let child = world.sim(c);
        if child.alive && child.father.is_none() && child.sire == Some(man) {
            world.sim_mut(c).father = Some(man);
            world.sim_mut(man).children.push(c);
        }
    }
}

/// Someone who is married may take up with somebody else.
fn look_around(world: &mut World, grown: &[SimId], id: SimId) {
    let s = world.sim(id);
    if !is_married(s) || s.lover.is_some() || s.starvation > 0.0 {
        return;
    }
    let chance = LOOKS * strays(s);
    if !world.affairs_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) || !could(world, id) {
        return;
    }
    let female = world.sim(id).is_female();
    let together = camp::gathered(world);
    let takes_to = |world: &World, x: SimId| {
        let (man, woman) = if female { (world.sim(x), world.sim(id)) } else { (world.sim(id), world.sim(x)) };
        life::wants_to_approach(man, woman) && life::accepts(woman, man)
    };
    let others: Vec<SimId> = grown
        .iter()
        .copied()
        .filter(|&x| world.sim(x).is_female() != female && world.sim(x).lover.is_none())
        .filter(|&x| (together || camp::same(world, id, x)) && could(world, x) && !too_close(world, id, x) && takes_to(world, x))
        .collect();
    let Some(&other) = others.choose(&mut world.affairs_rng) else { return };
    let man = if female { other } else { id };
    let standing = world.tribe.standing.get(&man).copied().unwrap_or(0.0);
    let willing = if is_married(world.sim(other)) { strays(world.sim(other)).sqrt() } else { FREE };
    if world.affairs_rng.gen_bool((willing * (1.0 + STANDING * (standing - 0.5))).clamp(0.0, 1.0) as f64) {
        let month = world.month;
        world.sim_mut(id).lover = Some((other, month));
        world.sim_mut(other).lover = Some((id, month));
        world.stats.affairs.begun += 1;
    }
}

/// Who a married woman's next child is by, if not by the man she lives with.
pub(crate) fn sire(world: &mut World, mother: SimId, mate: SimId) -> SimId {
    if !world.cfg.affairs {
        return mate;
    }
    world.stats.affairs.conceived += 1;
    let lover = world.sim(mother).lover.map(|l| l.0).filter(|&l| !crate::living::is(world, l) && !crate::living::is(world, mother) && world.sim(l).alive && world.sim(l).tribe == world.tribe.id);
    match lover {
        Some(l) if l != mate && world.affairs_rng.gen_bool(HIS as f64) => {
            world.stats.affairs.by_lover += 1;
            l
        }
        _ => mate,
    }
}

/// What a child has from its real father beyond the genome, where another man
/// takes it for his.
pub(crate) fn begotten(world: &mut World, child: SimId, mother: SimId, sire: SimId) {
    let k = maths::pick(&mut world.affairs_rng, 2);
    let (m, f) = (world.sim(mother).ancestry, world.sim(sire).ancestry);
    let lactase = world.sim(sire).lactase[k];
    let c = world.sim_mut(child);
    c.ancestry = std::array::from_fn(|k| (m[k] + f[k]) / 2.0);
    c.lactase[1] = lactase;
}

/// An affair is out: everybody it wrongs hears of it.
fn comes_out(world: &mut World, woman: SimId, man: SimId, since: u32) {
    world.stats.affairs.out += 1;
    part(world, woman, man);
    let husband = world.sim(woman).partner;
    let wives = marriage::spouses(world.sim(man));
    if world.cfg.crime {
        for id in [woman, man] {
            let s = world.sim_mut(id);
            s.infamy += SCANDAL * (1.0 - s.infamy);
        }
    }
    if let Some(h) = husband.filter(|&h| world.sim(h).alive) {
        deceived(world, h, woman, man, true);
        look_again(world, h, woman, Some(since));
    }
    let lets_him = world.tribe.customs[culture::POLYGYNY] * CUSTOMARY;
    for w in wives {
        if world.sim(w).alive && world.sim(man).alive && !world.affairs_rng.gen_bool(lets_him.clamp(0.0, 1.0) as f64) {
            deceived(world, w, man, woman, true);
        }
    }
    if [woman, man].iter().all(|&id| could(world, id) && !is_married(world.sim(id))) {
        wed(world, man, woman);
    }
}

/// Someone finds their husband or wife was with another, or believes it (`really`): what
/// they do about both.
fn deceived(world: &mut World, wronged: SimId, strayed: SimId, rival: SimId, really: bool) {
    let generosity = world.sim(wronged).t(Trait::Generosity) / 100.0;
    violence::resent(world, wronged, rival, RIVAL, Cause::Affair);
    violence::resent(world, wronged, strayed, STRAYED, Cause::Betrayed);
    if world.cfg.crime && world.affairs_rng.gen_bool((ACCUSES * (1.5 - generosity)).clamp(0.0, 1.0) as f64) {
        world.stats.affairs.tried += 1;
        let verdict = if really { crime::denounce(world, rival, wronged, Deed::Adultery) } else { crime::suspected(world, strayed, rival, wronged, Deed::Adultery) };
        match verdict {
            Verdict::Convicted => {
                world.stats.affairs.guilty += 1;
                world.stats.affairs.wronged += !really as u32;
                crime::satisfied(world, wronged, rival);
            }
            // Nobody both answer to, or nobody who would hear of it: they see to it
            // themself, one day.
            Verdict::NoJudge | Verdict::Acquitted => {
                world.stats.affairs.no_judge += (verdict == Verdict::NoJudge) as u32;
                violence::resent(world, wronged, rival, DENIED, Cause::Affair);
            }
        }
    }
    if ![wronged, strayed].iter().all(|&id| world.sim(id).alive) || !marriage::married(world.sim(wronged), strayed) {
        return;
    }
    let small = world.sim(wronged).children.iter().any(|&c| world.sim(c).alive && world.sim(c).is_born() && !world.sim(c).is_adult());
    let forgives = FORGIVES + GENEROUS * generosity + if small { FOR_THE_CHILDREN } else { 0.0 };
    if !world.affairs_rng.gen_bool(forgives.clamp(0.0, 1.0) as f64) {
        marriage::unpair(world, wronged, strayed);
        world.stats.affairs.left += 1;
        // With more kinds of case, whoever was left asks for what the marriage cost back (see `wrongs`).
        crate::wrongs::sue_for_marriage(world, wronged, strayed, really);
        if let Some(chief) = world.tribe.chief.filter(|c| [wronged, strayed, rival].contains(c)) {
            let tribe = people(world.tribe.id);
            let text = if chief == rival {
                format!("{} left {} over {}, chief of the {tribe}", person(wronged), person(strayed), person(chief))
            } else if chief == strayed {
                format!("{} left {}, chief of the {tribe}, over {}", person(wronged), person(chief), person(rival))
            } else {
                format!("{}, chief of the {tribe}, sent {} away over {}", person(chief), person(strayed), person(rival))
            };
            world.chronicle(ChronicleKind::Leadership, 1, world.tribe.id, text);
        }
    }
}

/// A husband who has been deceived looks at her children again. With an affair `since`
/// when, he suspects those conceived during it.
fn look_again(world: &mut World, man: SimId, woman: SimId, since: Option<u32>) {
    for c in world.sim(woman).children.clone() {
        let child = world.sim(c);
        if !child.alive || child.is_adult() || child.father != Some(man) {
            continue;
        }
        let conceived = world.month.saturating_sub(child.age);
        let during = since.is_some_and(|s| conceived >= s);
        let unlike = child.age >= RESEMBLES && child.sire != Some(man);
        let doubt = DOUBT + if during { DURING } else { 0.0 } + if unlike { LOOKS_LIKE } else { 0.0 };
        doubts(world, man, c, doubt);
    }
}

/// A man who is this sure that a child isn't his may have no more to do with it.
fn doubts(world: &mut World, man: SimId, child: SimId, doubt: f32) {
    let minds = INDIFFERENT + (1.0 - INDIFFERENT) * social::kin_bias(world.sim(man));
    if !world.affairs_rng.gen_bool((doubt * minds).clamp(0.0, 1.0) as f64) {
        return;
    }
    let own = world.sim(child).sire == Some(man);
    let t = &mut world.stats.affairs;
    t.disowned += !own as u32;
    t.disowned_own += own as u32;
    world.sim_mut(child).father = None;
    world.sim_mut(man).children.retain(|&c| c != child);
    if world.tribe.chief == Some(man) {
        world.stats.affairs.by_chiefs += 1;
        if world.sim(child).is_born() {
            let text = format!("{}, chief of the {}, would not have {} for a child of theirs", person(man), people(world.tribe.id), person(child));
            world.chronicle(ChronicleKind::Leadership, 1, world.tribe.id, text);
        }
    }
}

/// Jealous people see affairs where there are none, and now and then where there is one.
fn suspect(world: &mut World, grown: &[SimId], id: SimId) {
    let s = world.sim(id);
    let Some(partner) = s.partner.filter(|&p| s.alive && world.sim(p).alive) else { return };
    // People judge others by themselves.
    let jealous = JEALOUS * (1.0 - s.t(Trait::Generosity) / 100.0) * (0.5 + strays(s));
    if !world.affairs_rng.gen_bool(jealous.clamp(0.0, 1.0) as f64) || !could(world, id) {
        return;
    }
    let female = world.sim(partner).is_female();
    let others: Vec<SimId> = grown
        .iter()
        .copied()
        .filter(|&x| x != id && world.sim(x).is_female() != female && could(world, x) && camp::same(world, partner, x) && !too_close(world, partner, x))
        .collect();
    let Some(&rival) = others.choose(&mut world.affairs_rng) else { return };
    if let Some((lover, since)) = world.sim(partner).lover.filter(|l| l.0 == rival) {
        let (woman, man) = if female { (partner, lover) } else { (lover, partner) };
        comes_out(world, woman, man, since);
        return;
    }
    world.stats.affairs.imagined += 1;
    deceived(world, id, partner, rival, false);
    if world.sim(id).alive && world.sim(partner).alive {
        // Nobody likes to be thought that of.
        violence::resent(world, partner, id, RIVAL, Cause::Judged);
        if female {
            look_again(world, id, partner, Some(world.month));
        }
    }
}

/// Couples with nobody to raise together go their own ways now and then.
fn drift_apart(world: &mut World, grown: &[SimId]) {
    for &woman in grown {
        let s = world.sim(woman);
        let Some(man) = s.partner.filter(|_| s.is_female() && s.alive && s.carrying.is_none()) else { continue };
        let faithless = |id: SimId| 1.0 - world.sim(id).makeup.of(Gene::Fidelity) / 100.0;
        let chance = DRIFTS * faithless(woman) * faithless(man);
        if !world.affairs_rng.gen_bool(chance.clamp(0.0, 1.0) as f64) {
            continue;
        }
        let raising = world.sim(woman).children.iter().map(|&c| world.sim(c)).any(|c| c.alive && !c.is_adult());
        if !raising && world.sim(man).alive {
            marriage::unpair(world, man, woman);
            world.stats.affairs.drifted += 1;
        }
    }
}

/// Some children grow up to look like nobody's idea of their father's.
fn resemblances(world: &mut World, grown: &[SimId]) {
    for &woman in grown {
        if !world.sim(woman).is_female() {
            continue;
        }
        for c in world.sim(woman).children.clone() {
            let child = world.sim(c);
            let Some(man) = child.father.filter(|_| child.alive && child.age == RESEMBLES) else { continue };
            if child.sire != Some(man) && world.sim(man).alive && world.affairs_rng.gen_bool(REMARKED) {
                doubts(world, man, c, DURING + LOOKS_LIKE);
            }
        }
    }
}

/// Founders have any measure of it.
pub(crate) fn found(world: &mut World, members: &[SimId]) {
    if !world.cfg.affairs {
        return;
    }
    for &id in members {
        let target = world.affairs_rng.gen_range(1.0..=100.0);
        genes::found(world, id, Gene::Fidelity, target);
    }
}

/// Affairs going on, and the share of living children who have a father that isn't
/// theirs.
pub fn now(world: &World) -> (u32, f32) {
    let going = world.population().filter(|s| s.lover.is_some()).count() as u32 / 2;
    let (mut not_his, mut children) = (0u32, 0u32);
    for s in world.population().filter(|s| !s.is_adult() && s.father.is_some() && s.sire.is_some()) {
        children += 1;
        not_his += (s.sire != s.father) as u32;
    }
    (going, not_his as f32 / children.max(1) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Sex;
    use crate::world::Config;

    /// The only tribe, which is the active one: thirty grown people, unrelated and
    /// unmarried, who all take to each other, the first ten of them women.
    fn world(seed: u64) -> (World, Vec<SimId>) {
        let mut w = World::new(Config { affairs: true, crime: true, starting_population: 30, ..Config::bare() }, seed);
        w.activate(0);
        w.tribe.chief = None;
        let m = w.tribe.members.clone();
        for (i, &id) in m.iter().enumerate() {
            let tribe = w.tribe.id;
            let s = w.sim_mut(id);
            (s.sex, s.age, s.tribe, s.starvation, s.grieving_until) = (if i < 10 { Sex::Female } else { Sex::Male }, 25 * 12, tribe, 0.0, 0);
            (s.partner, s.mother, s.father, s.sire, s.patron) = (None, None, None, None, None);
            (s.wives, s.children) = (Vec::new(), Vec::new());
            for (t, v) in [(Trait::Attractiveness, 50.0), (Trait::Libido, 80.0), (Trait::Generosity, 0.0), (Trait::KinPreference, 50.0)] {
                s.traits.set(t, v);
            }
            s.makeup.put(Gene::Fidelity, 0.0);
        }
        (w, m)
    }

    fn lovers(w: &mut World, a: SimId, b: SimId) {
        (w.sim_mut(a).lover, w.sim_mut(b).lover) = (Some((b, 0)), Some((a, 0)));
    }

    #[test]
    fn the_faithless_stray_and_the_faithful_do_not() {
        let begun = |fidelity: f32, age: u32| {
            let (mut w, m) = world(3);
            for k in 0..10 {
                marriage::marry(&mut w, m[10 + k], m[k]);
            }
            for &id in &m {
                w.sim_mut(id).makeup.put(Gene::Fidelity, fidelity);
                w.sim_mut(id).age = age;
            }
            for _ in 0..24 {
                w.month += 1;
                month(&mut w);
            }
            w.stats.affairs.begun
        };
        assert!(begun(0.0, 25 * 12) > 5, "{}", begun(0.0, 25 * 12));
        assert!(begun(50.0, 25 * 12) < begun(0.0, 25 * 12));
        assert_eq!(begun(100.0, 25 * 12), 0);
        assert_eq!(begun(0.0, 17 * 12), 0, "nobody under eighteen");
        // Nor with their own family.
        let (mut w, m) = world(3);
        w.sim_mut(m[0]).sire = Some(m[12]);
        w.sim_mut(m[1]).sire = Some(m[12]);
        assert!(too_close(&w, m[0], m[12]) && too_close(&w, m[0], m[1]) && !too_close(&w, m[0], m[13]));
    }

    #[test]
    fn a_child_may_be_a_lovers_while_the_husband_takes_it_for_his() {
        let (mut w, m) = world(5);
        let (wife, husband, lover) = (m[0], m[10], m[11]);
        marriage::marry(&mut w, husband, wife);
        assert_eq!(sire(&mut w, wife, husband), husband);
        lovers(&mut w, wife, lover);
        for (id, target) in [(husband, 5.0), (lover, 95.0)] {
            let genes = genes::Polygene::founder(target, &mut w.affairs_rng);
            w.sim_mut(id).makeup.set(Gene::Fidelity, genes);
        }
        w.sim_mut(lover).ancestry = [0.25; crate::world::MAX_FOUNDING_TRIBES];
        for _ in 0..200 {
            w.sim_mut(wife).starvation = -1.0;
            w.sim_mut(wife).traits.set(Trait::Fertility, 100.0);
            w.sim_mut(wife).carrying = None;
            w.sim_mut(wife).children.clear();
            life::reproduction_stage(&mut w);
        }
        let of = |by: SimId| w.sims.iter().filter(|s| s.mother == Some(wife) && s.sire == Some(by)).collect::<Vec<_>>();
        let (his, not) = (of(husband), of(lover));
        assert!(his.len() > 10 && not.len() > 10, "{} and {}", his.len(), not.len());
        assert!(not.iter().all(|c| c.father == Some(husband)), "for all he knows");
        assert!(genes::mean(not.iter().copied(), Gene::Fidelity) > genes::mean(his.iter().copied(), Gene::Fidelity) + 20.0);
        assert!(not[0].ancestry != his[0].ancestry);
        assert_eq!((w.stats.affairs.by_lover as usize, w.stats.affairs.conceived as usize), (not.len(), not.len() + his.len() + 1));
    }

    #[test]
    fn what_comes_out_goes_before_a_judge_or_is_never_forgiven() {
        let run = |judged: bool, seed: u64| {
            let (mut w, m) = world(seed);
            let (wife, husband, lover, boss) = (m[0], m[10], m[11], m[12]);
            marriage::marry(&mut w, husband, wife);
            if judged {
                w.tribe.chief = Some(boss);
            }
            w.tribe.customs[culture::HARSHNESS] = 0.5;
            lovers(&mut w, wife, lover);
            comes_out(&mut w, wife, lover, 0);
            assert!(w.sim(wife).lover.is_none() && w.sim(lover).infamy > 0.0);
            (w, husband, lover)
        };
        let (mut guilty, mut nobody, mut left, mut wed) = (0, 0, 0, 0);
        for seed in 0..30 {
            let (w, husband, lover) = run(true, seed);
            guilty += w.stats.affairs.guilty;
            assert_eq!(w.stats.affairs.guilty, w.sim(lover).convictions as u32);
            let (w, husband2, lover2) = run(false, seed);
            assert_eq!((husband, lover), (husband2, lover2));
            assert!(w.sim(husband).grudges.iter().any(|g| g.against == lover), "a grudge to act on one day");
            nobody += w.stats.affairs.no_judge;
            left += w.stats.affairs.left;
            wed += w.stats.affairs.wed;
        }
        assert!(guilty > 3 && nobody > 3 && left > 5, "{guilty} {nobody} {left}");
        assert_eq!(wed, left, "and once she is free, they marry");
    }

    #[test]
    fn those_who_favour_kin_disown_a_child_they_doubt_rightly_or_not() {
        let disowned = |kin: f32, his: bool| {
            (0..200)
                .filter(|&seed| {
                    let (mut w, m) = world(seed % 4);
                    w.affairs_rng = rand::SeedableRng::seed_from_u64(seed);
                    let (wife, husband, lover, child) = (m[0], m[10], m[11], m[1]);
                    marriage::marry(&mut w, husband, wife);
                    w.sim_mut(husband).traits.set(Trait::KinPreference, kin);
                    let c = w.sim_mut(child);
                    (c.mother, c.father, c.sire, c.age) = (Some(wife), Some(husband), Some(if his { husband } else { lover }), 7 * 12);
                    w.sim_mut(wife).children.push(child);
                    w.sim_mut(husband).children.push(child);
                    w.month = 10 * 12;
                    look_again(&mut w, husband, wife, Some(12));
                    let out = w.sim(child).father.is_none();
                    assert_eq!(out, !w.sim(husband).children.contains(&child));
                    assert_eq!(out, !social::close_kin(w.sim(husband), w.sim(child)), "no kin of his any more");
                    assert_eq!((w.stats.affairs.disowned, w.stats.affairs.disowned_own), ((out && !his) as u32, (out && his) as u32));
                    out
                })
                .count()
        };
        let (kin, cold, wrongly) = (disowned(100.0, false), disowned(0.0, false), disowned(100.0, true));
        assert!(kin > wrongly && wrongly > cold && cold > 5, "{kin} {wrongly} {cold}");
    }

    #[test]
    fn the_jealous_accuse_the_innocent_and_marriages_with_nobody_to_raise_drift_apart() {
        let (mut w, m) = world(9);
        for k in 0..10 {
            marriage::marry(&mut w, m[10 + k], m[k]);
        }
        w.tribe.chief = Some(m[25]);
        for _ in 0..600 {
            for &id in &m {
                suspect(&mut w, &m, id);
            }
        }
        assert!(w.stats.affairs.imagined > 5 && w.stats.false_accusations > 0);
        let (mut w, m) = world(9);
        for k in 0..10 {
            marriage::marry(&mut w, m[10 + k], m[k]);
        }
        for k in 0..5 {
            w.sim_mut(m[k]).children.push(m[29]);
        }
        w.sim_mut(m[29]).age = 60;
        for _ in 0..200 {
            drift_apart(&mut w, &m);
        }
        let married = |k: usize| w.sim(m[k]).partner.is_some();
        assert!((0..5).all(married) && (5..10).filter(|&k| married(k)).count() < 3);
    }

    #[test]
    fn nothing_of_it_when_switched_off() {
        let mut w = World::new(Config { years: 40, ..Config::default().plain() }, 2);
        w.run();
        assert_eq!(w.stats.affairs, Tally::default());
        assert!(w.sims.iter().all(|s| s.lover.is_none() && s.makeup.of(Gene::Fidelity) == genes::MIDDLING));
        assert!(w.sims.iter().filter(|s| s.father.is_some()).all(|s| s.sire == s.father));
    }
}
