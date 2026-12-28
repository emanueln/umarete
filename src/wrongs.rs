//! Wrongs and punishments: more kinds of case, and each people's own way of punishing them.
//!
//! Before, a judge heard thefts, violence, adultery and quarrels over a field, and how hard they
//! came down was one harshness, the same in form everywhere: pay it back, a beating, exile or death
//! as it rose. With wrongs:
//!
//! - **More kinds of case.** A lender whose loan is long overdue takes the debtor before a judge
//!   (see `interest`), who believes what is written down; one whose husband or wife went with another
//!   and whom they left asks for what the marriage cost back; someone of little faith among a devout
//!   people may speak against the gods, and a priest who hears of it accuses them; and someone
//!   aggrieved and ambitious under a ruler where rank counts may plot against them, and be found
//!   out. Adultery and boundary quarrels go before the courts' benches too. (Sorcery belongs with
//!   witchcraft, a later hook.)
//! - **How a people punishes.** Each keeps a custom of how far it goes by fines, beatings, maiming,
//!   enslavement, exile and death, which drifts: fines where kin hold together and the law is
//!   written, beatings where rank counts, maiming and death where people are hard and ranked,
//!   enslavement where there are slaves, exile among the even. A sentence is still as hard as custom,
//!   the record, blood and the bench make it; the custom says what form it takes.
//! - **What was taken.** A theft is weighed by what was taken: a few months of food draws a fine
//!   or a beating, and only a great theft exile or death. The same for robbing the chief.
//! - **Rank.** A slave's hurt weighs less than a free person's and a noble's more, as far as rank
//!   counts. Each people's law also leans toward the rich or toward the poor, by how many great houses
//!   there are and who rules: a noble then answers for less, or for more, than a commoner. A
//!   commoner who sees a noble let off lightly for what was done to them holds it against those
//!   above them, and a noble made to answer for more holds it against the law.
//!
//! Rolls are on `World::wrongs_rng`. `--no-wrongs` turns it off.

use crate::belief;
use crate::crime::{self, Deed};
use crate::culture;
use crate::genes::Trait;
use crate::maths::{self, Maths};
use crate::sim::{Sim, SimId};
use crate::statecraft::{self, Regime};
use crate::world::{ChronicleKind, World, people, person};
use rand::Rng;
use std::collections::BTreeMap;

// ---- The custom ----

/// How far a people's custom moves toward what its ways favour in a year, and how far it may
/// wander either way.
const PULL: f32 = 0.08;
const WANDER: f32 = 0.04;

// ---- Sentences ----

/// How hard each form of punishment is, from a fine to death. With the slack below, a beating, exile
/// and death take as hard a sentence as they always did.
const HARM: [f32; 6] = [0.2, 0.45, 0.65, 0.6, 0.75, 1.0];
/// Below this, a convict only makes good what they did; how much harder than the sentence a form
/// may be; and how widely a sentence takes in forms about as hard as it.
const LIGHTEST: f32 = 0.25;
const SLACK: f32 = 0.1;
const WIDTH: f32 = 0.2;
/// The hardest form a quarrel over a field, a debt and a broken marriage can take.
const LAND: f32 = 0.5;
const MARRIAGE: f32 = 0.25;
/// A fine for a sentence as hard as can be, in months of food, and how many times what was taken
/// a thief pays.
const FINE: f32 = 6.0;
const TIMES: f32 = 2.0;
/// What someone sold for a wrong works off, in months of food.
pub(crate) const SOLD: f32 = 6.0;
/// Months a maimed convict is the worse for it, what it adds to their infamy out of what is left,
/// and the chance they die of it.
pub(crate) const MAIMED: u32 = 36;
pub(crate) const BRANDED: f32 = 0.3;
const MAIM_DEATH: f64 = 0.04;
/// What a broken marriage costs whoever broke it, in months of food.
pub(crate) const MARRIAGE_PRICE: f32 = 3.0;

// ---- Weighing ----

/// Least a theft draws, what more it can draw, and the months of food at which it draws half of that.
const PETTY: f32 = 0.3;
const GRAVE: f32 = 0.7;
const HALF: f32 = 12.0;
/// How much more lightly a theft from the chief is weighed against: it takes half as much to draw as much.
const TREACHERY: f32 = 0.5;
/// What a free person's standing counts for, and what rank adds; a slave's is nothing.
const FREE: f32 = 0.35;
const RANKED: f32 = 0.65;
/// How far the victim's standing moves a sentence, where rank is everything; and how far the
/// accused's does, where the law leans as far as it can.
const VICTIM: f32 = 0.3;
const PRIVILEGE: f32 = 0.4;
/// Sentences made lighter or harder by more than this for who the accused is are noticed; and the
/// grievance, at the most, of someone who sees whoever wronged them let off for it, or who is made
/// to answer for more than another would.
const NOTICED: f32 = 0.02;
const SLIGHTED: f32 = 0.5;
/// What speaking against the gods adds to a sentence among a people as devout as can be, and
/// plotting against the ruler.
const IMPIOUS: f32 = 0.3;
pub(crate) const TREASON: f32 = 0.35;

// ---- New cases ----

/// Grown people to each one looked at in a month for speaking against the gods or plotting.
const LOOKED_AT: usize = 150;
/// Chance that someone of no faith among a people as devout as can be speaks against the gods in a
/// month, and that a priest hears of it.
const SPEAKS: f32 = 0.15;
const HEARS: f32 = 0.5;
/// Chance that someone as aggrieved and ambitious as can be plots against a ruler where rank is
/// everything, and that the ruler finds out.
const PLOTS: f32 = 0.06;
const FOUND_OUT: f32 = 0.4;
/// Grievance from which someone would plot.
const AGGRIEVED: f32 = 0.3;

/// The kinds of wrong a judge hears.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Wrong {
    Theft,
    Violence,
    Land,
    Debt,
    Adultery,
    Marriage,
    Blasphemy,
    Treason,
}

impl Wrong {
    const COUNT: usize = 8;
    const NAMES: [&'static str; 8] = ["theft", "violence", "land", "debt", "adultery", "marriage", "blasphemy", "treason"];
}

/// The forms a sentence takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sentence {
    Fine,
    Beating,
    Maiming,
    Enslaved,
    Exile,
    Death,
    Restitution,
}

impl Sentence {
    const ALL: [Sentence; 6] = [Sentence::Fine, Sentence::Beating, Sentence::Maiming, Sentence::Enslaved, Sentence::Exile, Sentence::Death];
    const NAMES: [&'static str; 7] = ["fined", "beaten", "maimed", "sold", "exiled", "put to death", "only made it good"];
}

/// How a people punishes: how far it goes by each form, fine to death, and how far its law leans
/// toward the rich (up to 1) or the poor (down to −1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Custom {
    pub forms: [f32; 6],
    pub privilege: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub customs: BTreeMap<u32, Custom>,
}

/// What came of it, over a run.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    /// Sentences by the kind of wrong and their form.
    pub sentences: [[u32; 7]; Wrong::COUNT],
    /// Food paid in fines.
    pub fines: f64,
    /// Sentences made lighter, and harder, for rank, and wrongs to slaves weighed lighter.
    pub lighter: u32,
    pub harder: u32,
    pub slaves: u32,
    /// Cases brought of the newer kinds, by kind.
    pub brought: [u32; Wrong::COUNT],
    /// Of them, those that ended in a conviction.
    pub convicted: [u32; Wrong::COUNT],
}

pub fn on(world: &World) -> bool {
    world.cfg.wrongs
}

fn standing(s: &Sim, month: u32) -> f32 {
    if s.is_bound(month) || s.bond.is_some() { 0.0 } else { FREE + RANKED * s.rank.clamp(0.0, 1.0) }
}

/// Share of the active tribe's grown people who are of a great house.
fn nobles(world: &World) -> f32 {
    let grown = world.tribe.members.iter().map(|&m| world.sim(m)).filter(|s| s.alive && s.is_adult());
    let (n, of) = grown.fold((0, 0), |(n, of), s| (n + s.noble_house.is_some() as u32, of + 1));
    n as f32 / of.max(1) as f32
}

/// What the active tribe's ways favour.
fn leaning(world: &World) -> Custom {
    let t = &world.tribe;
    let rank = t.customs[culture::HIERARCHY].clamp(0.0, 1.0);
    let hard = t.customs[culture::HARSHNESS].clamp(0.0, 1.0);
    let law = if t.arts.law.is_some() { 1.0 } else { 0.0 };
    let slaves = if world.cfg.bondage { 1.0 } else { 0.0 };
    let forms = [
        0.3 + 0.3 * t.cohesion.clamp(0.0, 1.0) + 0.3 * law,
        0.4 + 0.3 * rank,
        0.6 * hard * rank,
        slaves * (0.2 + 0.5 * rank),
        0.2 + 0.5 * (1.0 - rank),
        0.7 * hard * (0.3 + 0.7 * rank),
    ];
    // Where the free all have a say, the law leans toward the many; where merchants rule, toward money.
    let say = if statecraft::on(world) {
        match t.state.regime {
            Regime::Council | Regime::League => -0.5,
            Regime::Merchants => 0.2,
            Regime::Kingship => 0.1,
            _ => 0.0,
        }
    } else {
        0.0
    };
    let privilege = -0.2 + 0.6 * rank + 1.0 * nobles(world) + say;
    Custom { forms, privilege: privilege.clamp(-1.0, 1.0) }
}

fn custom(world: &World) -> Custom {
    world.wrongs.customs.get(&world.tribe.id).copied().unwrap_or_else(|| leaning(world))
}

// ---- A people's month ----

/// Once a month in the active tribe: once a year the custom drifts, and some speak against the
/// gods or plot against the ruler.
pub(crate) fn tribe_month(world: &mut World) {
    if !on(world) {
        return;
    }
    let id = world.tribe.id;
    if world.month.is_multiple_of(12) {
        let tribes: Vec<u32> = world.tribes.iter().map(|t| t.id).chain([id]).collect();
        world.wrongs.customs.retain(|t, _| tribes.contains(t));
    }
    if !world.wrongs.customs.contains_key(&id) || world.month.is_multiple_of(12) {
        drift(world);
    }
    if world.cfg.crime {
        speak_and_plot(world);
    }
}

fn drift(world: &mut World) {
    let id = world.tribe.id;
    let to = leaning(world);
    let (c, pull) = match world.wrongs.customs.get(&id) {
        Some(&c) => (c, PULL),
        None => (to, 0.0),
    };
    let rng = &mut world.wrongs_rng;
    let mut forms = c.forms;
    for (x, t) in forms.iter_mut().zip(to.forms) {
        *x = (*x + (t - *x) * pull + rng.gen_range(-WANDER..=WANDER)).clamp(0.0, 1.0);
    }
    let privilege = (c.privilege + (to.privilege - c.privilege) * pull + rng.gen_range(-WANDER..=WANDER)).clamp(-1.0, 1.0);
    world.wrongs.customs.insert(id, Custom { forms, privilege });
}

/// A people that broke away from another goes by its ways.
pub(crate) fn inherit(world: &mut World, parent: u32, child: u32) {
    if !on(world) {
        return;
    }
    if let Some(&c) = world.wrongs.customs.get(&parent) {
        world.wrongs.customs.insert(child, c);
    }
}

/// A few grown people are looked at: the faithless among the devout may speak against the gods,
/// and the aggrieved and ambitious plot against a ruler.
fn speak_and_plot(world: &mut World) {
    let month = world.month;
    let grown: Vec<SimId> = world.tribe.members.iter().copied().filter(|&m| { let s = world.sim(m); s.alive && s.is_adult() && !s.is_bound(month) }).collect();
    if grown.is_empty() {
        return;
    }
    let t = &world.tribe;
    let (faith, rank) = (t.customs[culture::FAITH].clamp(0.0, 1.0), t.customs[culture::HIERARCHY].clamp(0.0, 1.0));
    let gods = world.cfg.belief && t.faith != belief::NO_FAITH;
    let chief = t.chief.filter(|&c| world.sim(c).alive);
    let priest = if gods { belief::priest_of(world, t, t.faith) } else { None };
    for _ in 0..grown.len().div_ceil(LOOKED_AT) {
        let who = grown[maths::pick(&mut world.wrongs_rng, grown.len())];
        // Whoever was looked at already may have died for it.
        if !world.sim(who).alive || crate::living::is(world, who) {
            continue;
        }
        let s = world.sim(who);
        // Speaking against the gods.
        if let Some(p) = priest.filter(|&p| p != who && world.sim(p).alive) {
            let doubt = 1.0 - s.norms[culture::FAITH].clamp(0.0, 1.0);
            if world.wrongs_rng.gen_bool((SPEAKS * doubt * doubt * faith).clamp(0.0, 1.0) as f64) && world.wrongs_rng.gen_bool(HEARS as f64) {
                accuse(world, who, p, Deed::Blasphemy, crime::WORD, true);
            }
        }
        // Plotting against the ruler.
        let s = world.sim(who);
        if let Some(c) = chief.filter(|&c| c != who && world.sim(who).alive) {
            let sore = ((s.grievance - AGGRIEVED) / (1.0 - AGGRIEVED)).clamp(0.0, 1.0);
            let plots = PLOTS * sore * s.t(Trait::Ambition) / 100.0 * rank;
            if plots > 0.0 && world.wrongs_rng.gen_bool(plots.clamp(0.0, 1.0) as f64) && world.wrongs_rng.gen_bool(FOUND_OUT as f64) {
                let verdict = accuse(world, who, c, Deed::Treason, crime::WORD, true);
                verdict.then(world, move |world, verdict| {
                    // Whoever is put to death for it is in the annals already.
                    if verdict == crime::Verdict::Convicted && world.sim(who).alive {
                        let text = format!("{} was found to be plotting against {}, ruler of the {}", person(who), person(c), people(world.tribe.id));
                        world.chronicle(ChronicleKind::Leadership, 1, world.tribe.id, text);
                    }
                });
            }
        }
    }
}

/// A case of one of the newer kinds is brought.
fn accuse(world: &mut World, accused: SimId, victim: SimId, deed: Deed, evidence: f32, really: bool) -> crime::Verdict {
    let wrong = match deed {
        Deed::Debt => Wrong::Debt,
        Deed::Marriage => Wrong::Marriage,
        Deed::Blasphemy => Wrong::Blasphemy,
        _ => Wrong::Treason,
    };
    world.stats.wrongs.brought[wrong as usize] += 1;
    let verdict = crime::bring(world, accused, victim, deed, evidence, really);
    verdict.then(world, move |world, v| world.stats.wrongs.convicted[wrong as usize] += (v == crime::Verdict::Convicted) as u32);
    verdict
}

/// A lender takes a debtor before a judge, with a record or a written law to show for it, as far
/// as `written` goes. Returns whether the judge finds for the lender.
#[cfg(test)]
fn sue_for_debt(world: &mut World, lender: SimId, debtor: SimId, written: f32) -> bool {
    debt_case(world, lender, debtor, written) == crime::Verdict::Convicted
}

pub(crate) fn debt_case(world: &mut World, lender: SimId, debtor: SimId, written: f32) -> crime::Verdict {
    let evidence = crime::WORD + (crime::DOCUMENT - crime::WORD) * written.clamp(0.0, 1.0);
    accuse(world, debtor, lender, Deed::Debt, evidence, true)
}

/// Someone left by a husband or wife who went with another asks for what the marriage cost back.
pub(crate) fn sue_for_marriage(world: &mut World, wronged: SimId, strayed: SimId, really: bool) {
    if !on(world) || !world.cfg.crime || !world.sim(strayed).alive {
        return;
    }
    let evidence = if really { 0.9 } else { 0.3 };
    accuse(world, strayed, wronged, Deed::Marriage, evidence, really);
}

// ---- Sentences ----

/// How hard a sentence is, once a people's law has weighed what was taken, and the standing of the
/// accused and of the victim.
pub(crate) fn weight(world: &World, wrong: Wrong, taken: Option<f32>, (accused, victim): (SimId, SimId), severity: f32) -> (f32, f32, f32, f32) {
    let c = custom(world);
    let rank = world.tribe.customs[culture::HIERARCHY].clamp(0.0, 1.0);
    let mut severity = severity;
    match wrong {
        Wrong::Theft => {
            // What the chief's own household takes is weighed as if it were more.
            let v = taken.unwrap_or(0.0).max(0.0);
            let half = if matches!(world.tribe.chief, Some(ch) if ch == victim) { HALF * TREACHERY } else { HALF };
            severity = severity.min(PETTY + GRAVE * v / (v + half));
        }
        Wrong::Blasphemy => severity += IMPIOUS * world.tribe.customs[culture::FAITH].clamp(0.0, 1.0),
        Wrong::Treason => severity += TREASON,
        _ => {}
    }
    let month = world.month;
    let (a, v) = (world.sim(accused), world.sim(victim));
    let (by, to) = (standing(a, month), standing(v, month));
    // A slave's hurt weighs less, a noble's more.
    let for_victim = VICTIM * rank * (to - FREE);
    let for_accused = -PRIVILEGE * c.privilege * (by - FREE);
    (severity + for_victim + for_accused, for_accused, by, to)
}

pub(crate) fn weigh(world: &mut World, wrong: Wrong, taken: Option<f32>, (accused, victim): (SimId, SimId), severity: f32) -> f32 {
    let (severity, for_accused, by, to) = weight(world, wrong, taken, (accused, victim), severity);
    let v = world.sim(victim);
    world.stats.wrongs.slaves += (to == 0.0 && v.alive) as u32;
    if for_accused <= -NOTICED {
        // Whoever sees someone above them let off lightly for it holds it against those above them.
        world.stats.wrongs.lighter += 1;
        if world.sim(victim).alive && to < by {
            world.sim_mut(victim).grievance += SLIGHTED * -for_accused / (PRIVILEGE * RANKED);
        }
    } else if for_accused >= NOTICED {
        // Whoever is made to answer for more than another would holds it against the law: the great where
        // it protects the poor, the poor and the bound where it favours the rich.
        world.stats.wrongs.harder += 1;
        world.sim_mut(accused).grievance += SLIGHTED * for_accused / (PRIVILEGE * RANKED);
    }
    severity
}

/// The form a sentence of this hardness takes, by the people's custom.
fn forms(world: &World, wrong: Wrong, severity: f32) -> Option<Vec<(Sentence, f32)>> {
    let most = match wrong {
        Wrong::Debt => 0.0,
        Wrong::Marriage => MARRIAGE,
        Wrong::Land => LAND,
        _ => 1.0,
    };
    if severity < LIGHTEST || most < HARM[0] {
        return None;
    }
    let c = custom(world);
    let bondage = world.cfg.bondage;
    Some(Sentence::ALL.iter().zip(HARM).zip(c.forms).filter_map(|((&s, h), w)| {
        let fits = h <= severity + SLACK && h <= most && (s != Sentence::Enslaved || bondage);
        let off = (h - severity) / WIDTH;
        (fits && w > 0.0).then(|| (s, w * (-off * off).e_to()))
    }).collect())
}

pub(crate) fn likely(world: &World, wrong: Wrong, severity: f32) -> Sentence {
    let Some(choices) = forms(world, wrong, severity) else { return Sentence::Restitution };
    choices.into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).map_or(Sentence::Fine, |x| x.0)
}

pub(crate) fn form(world: &mut World, wrong: Wrong, severity: f32) -> Sentence {
    let Some(weighed) = forms(world, wrong, severity) else { return Sentence::Restitution };
    let total: f32 = weighed.iter().map(|x| x.1).sum();
    if total <= 0.0 {
        return Sentence::Fine;
    }
    let mut roll = world.wrongs_rng.gen_range(0.0..total);
    for &(s, w) in &weighed {
        if roll < w {
            return s;
        }
        roll -= w;
    }
    weighed[weighed.len() - 1].0
}

/// What a fine of this hardness comes to, for a theft of this much.
pub(crate) fn fine(severity: f32, taken: Option<f32>) -> f32 {
    (FINE * severity).max(TIMES * taken.unwrap_or(0.0))
}

pub(crate) fn fined(world: &mut World, paid: f32) {
    world.stats.wrongs.fines += paid as f64;
}

/// Whether a maimed convict dies of it.
pub(crate) fn dies_of_it(world: &mut World) -> bool {
    world.wrongs_rng.gen_bool(MAIM_DEATH)
}

pub(crate) fn sentenced(world: &mut World, wrong: Wrong, form: Sentence) {
    world.stats.wrongs.sentences[wrong as usize][form as usize] += 1;
}

// ---- Telling of it ----

fn pct(a: u32, b: u32) -> f32 {
    100.0 * a as f32 / b.max(1) as f32
}

fn mean(world: &World) -> Custom {
    let n = world.wrongs.customs.len().max(1) as f32;
    let mut forms = [0.0; 6];
    let mut privilege = 0.0;
    for c in world.wrongs.customs.values() {
        forms.iter_mut().zip(c.forms).for_each(|(x, y)| *x += y / n);
        privilege += c.privilege / n;
    }
    Custom { forms, privilege }
}

pub(crate) fn line(world: &World) -> String {
    let t = &world.stats.wrongs;
    let of = |w: Wrong| t.sentences[w as usize].iter().sum::<u32>();
    let kinds: Vec<String> = (0..Wrong::COUNT).map(|k| format!("{} {}", t.sentences[k].iter().sum::<u32>(), Wrong::NAMES[k])).collect();
    let forms: Vec<String> = (0..7).map(|f| format!("{} {}", (0..Wrong::COUNT).map(|k| t.sentences[k][f]).sum::<u32>(), Sentence::NAMES[f])).collect();
    let thefts = t.sentences[Wrong::Theft as usize];
    let newer: Vec<String> = [Wrong::Debt, Wrong::Marriage, Wrong::Blasphemy, Wrong::Treason].iter().map(|&w| format!("{} for {} ({} convicted)", t.brought[w as usize], Wrong::NAMES[w as usize], t.convicted[w as usize])).collect();
    let m = mean(world);
    let (rich, poor) = world.wrongs.customs.values().fold((0, 0), |(r, p), c| (r + (c.privilege > 0.2) as u32, p + (c.privilege < -0.2) as u32));
    format!(
        "Wrongs: sentences for {}; {}; {:.0} food in fines; of convicted thieves {:.1}% were put to death and {:.1}% exiled; cases brought {}; {} sentences lighter for rank and {} harder, {} wrongs to slaves weighed lighter; customs now go by fines {:.2}, beatings {:.2}, maiming {:.2}, selling {:.2}, exile {:.2} and death {:.2}, and the law leans {:+.2} toward the rich ({} peoples favour them, {} protect the poor)",
        kinds.join(", "), forms.join(", "), t.fines, pct(thefts[Sentence::Death as usize], of(Wrong::Theft)), pct(thefts[Sentence::Exile as usize], of(Wrong::Theft)),
        newer.join(", "), t.lighter, t.harder, t.slaves,
        m.forms[0], m.forms[1], m.forms[2], m.forms[3], m.forms[4], m.forms[5], m.privilege, rich, poor
    )
}

/// Yearly snapshot for CSV export.
#[derive(Clone, Copy, Debug, Default)]
pub struct Year {
    pub brought: u32,
    pub fined: u32,
    pub maimed: u32,
    pub sold: u32,
    pub put_to_death: u32,
    pub thieves_put_to_death: u32,
    pub privilege: f32,
}

pub(crate) const CSV_HEAD: &str = ",wrong_cases_new,wrong_fined,wrong_maimed,wrong_sold,wrong_put_to_death,wrong_thieves_put_to_death,wrong_privilege";

impl Year {
    pub(crate) fn csv(&self) -> String {
        format!(",{},{},{},{},{},{},{:.3}", self.brought, self.fined, self.maimed, self.sold, self.put_to_death, self.thieves_put_to_death, self.privilege)
    }
}

pub(crate) fn year(world: &World) -> Year {
    if !on(world) {
        return Year::default();
    }
    let t = &world.stats.wrongs;
    let all = |f: Sentence| (0..Wrong::COUNT).map(|k| t.sentences[k][f as usize]).sum::<u32>();
    Year {
        brought: t.brought.iter().sum(),
        fined: all(Sentence::Fine),
        maimed: all(Sentence::Maiming),
        sold: all(Sentence::Enslaved),
        put_to_death: all(Sentence::Death),
        thieves_put_to_death: t.sentences[Wrong::Theft as usize][Sentence::Death as usize],
        privilege: mean(world).privilege,
    }
}

pub(crate) fn fingerprint(world: &World, mut mix: impl FnMut(u32)) {
    for (&t, c) in &world.wrongs.customs {
        mix(t);
        c.forms.iter().for_each(|f| mix(f.to_bits()));
        mix(c.privilege.to_bits());
    }
    let draws = world.wrongs_rng.get_word_pos();
    (0..128).step_by(32).for_each(|i| mix((draws >> i) as u32));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::specialists::Role;
    use crate::world::Config;

    /// Grown free people of middling traits, all in one camp and each their own head, under a chief.
    fn world(people: u32) -> (World, Vec<SimId>) {
        let cfg = Config { wrongs: true, crime: true, belief: true, specialists: true, capacity: 300.0, starting_population: people, spoilage: 0.0, ..Config::bare() };
        let mut w = World::new(cfg, 7);
        w.activate(0);
        let m = w.tribe.members.clone();
        for &id in &m {
            for t in Trait::ALL {
                w.sim_mut(id).traits.set(t, 50.0);
            }
            let s = w.sim_mut(id);
            (s.age, s.camp, s.patron, s.faith, s.rank, s.partner, s.mother, s.father, s.grievance) = (30 * 12, 0, None, 1, 0.0, None, None, None, 0.0);
            s.norms[culture::FAITH] = 0.5;
        }
        w.tribe.faith = 1;
        w.tribe.chief = Some(m[0]);
        (w, m)
    }

    fn set(w: &mut World, forms: [f32; 6], privilege: f32) {
        w.wrongs.customs.insert(w.tribe.id, Custom { forms, privilege });
    }

    #[test]
    fn whoever_is_played_does_not_plot_against_the_ruler() {
        let (mut w, m) = world(2);
        w.tribe.customs[culture::HIERARCHY] = 1.0;
        w.sim_mut(m[1]).traits.set(Trait::Ambition, 100.0);
        crate::living::play_here(&mut w, m[1]);
        for _ in 0..2000 {
            w.sim_mut(m[1]).grievance = 1.0;
            speak_and_plot(&mut w);
        }
        assert_eq!(w.stats.wrongs.brought[Wrong::Treason as usize], 0);
    }

    #[test]
    fn without_wrongs_nothing_is_drawn() {
        let (mut w, _) = world(8);
        w.cfg.wrongs = false;
        for _ in 0..24 {
            w.month += 1;
            tribe_month(&mut w);
        }
        assert!(w.wrongs.customs.is_empty());
        assert_eq!(w.wrongs_rng.get_word_pos(), 0);
    }

    #[test]
    fn a_marriage_suit_over_nothing_is_a_false_accusation() {
        let (mut w, m) = world(8);
        set(&mut w, [0.5; 6], 0.0);
        sue_for_marriage(&mut w, m[3], m[4], true);
        assert_eq!((w.stats.accusations, w.stats.false_accusations), (1, 0));
        sue_for_marriage(&mut w, m[3], m[4], false);
        assert_eq!((w.stats.accusations, w.stats.false_accusations), (2, 1));
    }

    #[test]
    fn the_altar_shelters_a_plotter_but_not_a_debtor_or_a_blasphemer() {
        let (mut w, m) = world(8);
        w.cfg.procedure = true;
        // Hard judges, among a people that only ever fines, so that whoever is convicted lives to be accused again.
        w.tribe.customs[culture::HARSHNESS] = 1.0;
        set(&mut w, [1.0, 0.0, 0.0, 0.0, 0.0, 0.0], 0.0);
        for &id in &m {
            w.sim_mut(id).norms[culture::FAITH] = 1.0;
        }
        w.sim_mut(m[1]).role = Some(Role::Priest);
        // The ruler judges, over someone else's wrong.
        let mut fled = |deed: Deed| {
            for _ in 0..300 {
                w.sim_mut(m[4]).beaten_until = 0;
                w.procedure.strain.clear();
                assert_ne!(crime::bring(&mut w, m[4], m[3], deed, 0.0, true), crime::Verdict::NoJudge);
            }
            std::mem::take(&mut w.stats.procedure.fled)
        };
        assert_eq!(fled(Deed::Debt) + fled(Deed::Marriage) + fled(Deed::Blasphemy), 0);
        assert!(fled(Deed::Treason) > 0);
    }

    #[test]
    fn a_theft_is_weighed_by_what_was_taken() {
        let (mut w, m) = world(8);
        set(&mut w, [0.5; 6], 0.0);
        let weigh_theft = |w: &mut World, taken: f32, victim: SimId| weigh(w, Wrong::Theft, Some(taken), (m[1], victim), 1.0);
        let small = weigh_theft(&mut w, 1.0, m[2]);
        assert!(small < 0.36, "a month's food draws no more than a beating: {small}");
        assert!(weigh_theft(&mut w, 6.0, m[2]) < 0.65, "half a year's draws no exile");
        assert!(weigh_theft(&mut w, 100.0, m[2]) >= 0.9, "only a great theft can cost a life");
        assert!(weigh_theft(&mut w, 6.0, m[0]) > weigh_theft(&mut w, 6.0, m[2]), "robbing the chief is weighed as more");
        assert_eq!(weigh(&mut w, Wrong::Violence, None, (m[1], m[2]), 0.7), 0.7, "between free equals nothing else counts");
    }

    #[test]
    fn rank_weighs_on_both_sides() {
        let (mut w, m) = world(8);
        w.tribe.customs[culture::HIERARCHY] = 1.0;
        set(&mut w, [0.5; 6], 1.0);
        let free = weigh(&mut w, Wrong::Violence, None, (m[1], m[2]), 0.5);
        w.sim_mut(m[3]).bound_until = w.month + 100;
        assert!(weigh(&mut w, Wrong::Violence, None, (m[1], m[3]), 0.5) < free, "a slave's hurt weighs less");
        assert_eq!(w.stats.wrongs.slaves, 1);
        // Where the law favours the rich, a noble answers for less, and the commoner they wronged minds.
        w.sim_mut(m[4]).rank = 1.0;
        assert!(weigh(&mut w, Wrong::Violence, None, (m[4], m[2]), 0.5) < free);
        assert!(w.stats.wrongs.lighter == 1 && w.sim(m[2]).grievance > 0.0);
        // Where it protects the poor, for more, and the noble minds.
        set(&mut w, [0.5; 6], -1.0);
        assert!(weigh(&mut w, Wrong::Violence, None, (m[4], m[2]), 0.5) > free);
        assert!(w.stats.wrongs.harder == 1 && w.sim(m[4]).grievance > 0.0);
    }

    #[test]
    fn each_people_punishes_its_own_way() {
        let (mut w, _) = world(8);
        let forms = |w: &mut World, custom: [f32; 6], wrong: Wrong, severity: f32| {
            set(w, custom, 0.0);
            (0..100).map(|_| form(w, wrong, severity)).collect::<Vec<_>>()
        };
        assert!(forms(&mut w, [1.0, 0.0, 0.0, 0.0, 0.0, 0.0], Wrong::Violence, 0.5).iter().all(|&f| f == Sentence::Fine));
        assert!(forms(&mut w, [0.0, 1.0, 0.0, 0.0, 0.0, 0.0], Wrong::Violence, 0.5).iter().all(|&f| f == Sentence::Beating));
        let hard = forms(&mut w, [0.0, 0.0, 1.0, 0.0, 1.0, 1.0], Wrong::Violence, 0.8);
        assert!(hard.contains(&Sentence::Maiming) && hard.contains(&Sentence::Exile) && !hard.contains(&Sentence::Death), "death wants a sentence as hard as ever");
        assert!(forms(&mut w, [1.0; 6], Wrong::Violence, 0.95).contains(&Sentence::Death));
        assert!(!forms(&mut w, [1.0; 6], Wrong::Violence, 0.95).contains(&Sentence::Enslaved), "nobody is sold where nobody keeps slaves");
        assert!(forms(&mut w, [1.0; 6], Wrong::Land, 1.0).iter().all(|&f| matches!(f, Sentence::Fine | Sentence::Beating)), "nobody is driven out over a boundary");
        assert!(forms(&mut w, [1.0; 6], Wrong::Debt, 1.0).iter().all(|&f| f == Sentence::Restitution));
        assert!(forms(&mut w, [1.0; 6], Wrong::Theft, 0.1).iter().all(|&f| f == Sentence::Restitution));
    }

    #[test]
    fn a_convict_is_sentenced_by_custom() {
        let (mut w, m) = world(8);
        w.tribe.customs[culture::HARSHNESS] = 0.7;
        set(&mut w, [0.0, 0.0, 1.0, 0.0, 0.0, 0.0], 0.0);
        for _ in 0..20 {
            let s = w.sim_mut(m[1]);
            (s.alive, s.infamy, s.beaten_until) = (true, 0.0, 0);
            crate::crime::denounce(&mut w, m[1], m[2], Deed::Beating);
        }
        let maimed = w.stats.wrongs.sentences[Wrong::Violence as usize][Sentence::Maiming as usize];
        assert!(maimed > 0, "{:?}", w.stats.wrongs);
        assert!(w.sim(m[1]).beaten_until >= w.month + MAIMED || !w.sim(m[1]).alive);
        // A small theft is fined, whatever the people's harshness.
        set(&mut w, [1.0, 1.0, 1.0, 1.0, 1.0, 1.0], 0.0);
        w.tribe.customs[culture::HARSHNESS] = 1.0;
        for _ in 0..20 {
            let s = w.sim_mut(m[3]);
            (s.infamy, s.store) = (0.0, 20.0);
            crate::crime::denounce(&mut w, m[3], m[2], Deed::Food(0.5));
        }
        let thefts = w.stats.wrongs.sentences[Wrong::Theft as usize];
        assert!(thefts[Sentence::Death as usize] == 0 && thefts[Sentence::Exile as usize] == 0 && thefts[Sentence::Fine as usize] > 0, "{thefts:?}");
        assert!(w.stats.wrongs.fines > 0.0);
    }

    #[test]
    fn the_faithless_speak_against_the_gods_and_the_aggrieved_plot() {
        let (mut w, m) = world(10);
        w.tribe.customs[culture::FAITH] = 1.0;
        w.tribe.customs[culture::HIERARCHY] = 1.0;
        let p = w.sim_mut(m[9]);
        p.role = Some(Role::Priest);
        p.norms[culture::FAITH] = 1.0;
        for &x in &m[1..9] {
            let s = w.sim_mut(x);
            s.norms[culture::FAITH] = 0.0;
            s.traits.set(Trait::Ambition, 100.0);
        }
        for _ in 0..600 {
            w.month += 1;
            for &x in &m[1..9] {
                let s = w.sim_mut(x);
                (s.alive, s.grievance) = (true, 1.0);
            }
            tribe_month(&mut w);
        }
        let t = w.stats.wrongs;
        assert!(t.brought[Wrong::Blasphemy as usize] > 0 && t.brought[Wrong::Treason as usize] > 0, "{t:?}");
        assert!(t.convicted[Wrong::Treason as usize] > 0, "{t:?}");
    }

    #[test]
    fn a_lender_does_better_with_it_written_down() {
        let (mut w, m) = world(8);
        set(&mut w, [0.5; 6], 0.0);
        let won = |w: &mut World, written: f32| (0..300).filter(|_| { w.sim_mut(m[1]).infamy = 0.0; sue_for_debt(w, m[2], m[1], written) }).count();
        let (spoken, written) = (won(&mut w, 0.0), won(&mut w, 1.0));
        assert!(written > spoken + 30, "{spoken} {written}");
        assert_eq!(w.stats.wrongs.brought[Wrong::Debt as usize], 600);
        assert_eq!(w.stats.wrongs.sentences[Wrong::Debt as usize][Sentence::Restitution as usize] as usize, spoken + written, "a debtor is only made to pay");
        // Whoever was left asks for what the marriage cost back.
        w.sim_mut(m[4]).coin = 10.0;
        sue_for_marriage(&mut w, m[3], m[4], true);
        assert_eq!(w.stats.wrongs.brought[Wrong::Marriage as usize], 1);
    }

    #[test]
    fn customs_drift_with_a_peoples_ways_and_go_with_those_who_leave() {
        let (mut w, m) = world(8);
        w.tribe.customs[culture::HIERARCHY] = 0.0;
        tribe_month(&mut w);
        let first = w.wrongs.customs[&w.tribe.id];
        assert!(first.forms[3] <= WANDER && first.forms[4] > first.forms[2], "no slaves to sell, and the even drive out: {first:?}");
        w.tribe.arts.law = Some(crate::civic::Law { since: 0, by: m[0], harsh: 0.5 });
        w.tribe.customs[culture::HIERARCHY] = 1.0;
        w.tribe.customs[culture::HARSHNESS] = 1.0;
        for _ in 0..12 * 60 {
            w.month += 1;
            tribe_month(&mut w);
        }
        let later = w.wrongs.customs[&w.tribe.id];
        assert!(later.forms[0] > first.forms[0] && later.forms[5] > first.forms[5] + 0.3 && later.privilege > first.privilege + 0.3, "{first:?} {later:?}");
        let tribe = w.tribe.id;
        inherit(&mut w, tribe, 99);
        assert_eq!(w.wrongs.customs[&99], later);
    }

    #[test]
    fn csv_columns_match_header() {
        let (w, _) = world(4);
        assert_eq!(CSV_HEAD.split(',').count(), year(&w).csv().split(',').count());
    }
}
