//! One person's share of the month. What they choose to do comes out of their work.
//! The page asks the same question as a command does, before a day or a die is spent.

use crate::chronicle::{list, or_null, text};
use crate::genes::Trait;
use crate::god::Act;
use crate::intertribal;
use crate::world::Aim;
use crate::petitioner::{self, Names};
use crate::sim::{ages, Sim, SimId};
use crate::tech::{self, Artifact, Tech};
use crate::world::{ChronicleKind, World, person, people};
use crate::{bosses, camp, crews, crime, farm, household, life, marriage, patronage, politics, rest, skills, social, specialists, vice, violence, warbands};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub(crate) const STREAM: u64 = 0x4c49_5645_414c_4946;
const DAYS: u8 = 20;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Work {
    Hard,
    #[default]
    Usual,
    Little,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    Talk(SimId), Gift(SimId, u32), Court(SimId), Wed(SimId), Refuse(SimId), Part(SimId),
    Learn(SimId, Tech), Steal(SimId), Fight(SimId), Forgive(SimId), Ask(SimId),
    Follow(SimId), Rally(SimId), Recruit(SimId), Rob(SimId), Press(SimId),
    Alone, Feast, Band, QuitGang, QuitWarband, Seat, Train, Hone(usize), Ponder,
    Raid(u32), Seize(u32), Conquer(u32), Join(u32), Move(usize), Work(Work), Children(bool),
}

use Deed::*;

impl Deed {
    pub(crate) fn read(words: &[&str], technique: fn(&str) -> Option<Tech>) -> Result<Self, String> {
        let number = |s: &str| s.parse::<u32>().map_err(|_| format!("expected a number in place of {s}"));
        Ok(match words {
            ["talk", x] => Talk(number(x)?),
            ["gift", x, n] => Gift(number(x)?, number(n)?),
            ["court", x] => Court(number(x)?),
            ["wed", x] => Wed(number(x)?),
            ["refuse", x] => Refuse(number(x)?),
            ["part", x] => Part(number(x)?),
            ["learn", x, words @ ..] => Learn(number(x)?, technique(&words.join(" ")).ok_or("what would you learn?")?),
            ["steal", x] => Steal(number(x)?),
            ["fight", x] => Fight(number(x)?),
            ["forgive", x] => Forgive(number(x)?),
            ["ask", x] => Ask(number(x)?),
            ["follow", x] => Follow(number(x)?),
            ["rally", x] => Rally(number(x)?),
            ["recruit", x] => Recruit(number(x)?),
            ["rob", x] => Rob(number(x)?),
            ["press", x] => Press(number(x)?),
            ["alone"] => Alone,
            ["feast"] => Feast,
            ["band"] => Band,
            ["quit", "gang"] => QuitGang,
            ["quit", "warband"] => QuitWarband,
            ["seat"] => Seat,
            ["train"] => Train,
            ["hone", k] => Hone(skills::NAMES[..skills::FIGHTING].iter().position(|s| s == k).ok_or("which skill?")?),
            ["ponder"] => Ponder,
            ["raid", t] => Raid(number(t)?),
            ["seize", t] => Seize(number(t)?),
            ["conquer", t] => Conquer(number(t)?),
            ["join", t] => Join(number(t)?),
            ["move", c] => Move(number(c)? as usize),
            ["work", "hard"] => Work(Work::Hard),
            ["work", "usual"] => Work(Work::Usual),
            ["work", "little"] => Work(Work::Little),
            ["children", "yes"] => Children(true),
            ["children", "no"] => Children(false),
            _ => return Err("no such deed".into()),
        })
    }

    fn other(self) -> Option<SimId> {
        match self {
            Talk(x) | Gift(x, _) | Court(x) | Wed(x) | Refuse(x) | Part(x) | Learn(x, _) | Steal(x) | Fight(x)
            | Forgive(x) | Ask(x) | Follow(x) | Rally(x) | Recruit(x) | Rob(x) | Press(x) => Some(x),
            _ => None,
        }
    }

    fn aim(self) -> Option<(u32, Aim)> {
        match self {
            Raid(t) => Some((t, Aim::Raid)),
            Seize(t) => Some((t, Aim::Land)),
            Conquer(t) => Some((t, Aim::Conquest)),
            _ => None,
        }
    }

    fn young(self) -> bool {
        matches!(self, Talk(_) | Gift(..) | Learn(..) | Hone(_) | Work(_) | Children(_))
    }

    fn everyday(self) -> bool {
        matches!(self, Talk(_) | Gift(..) | Court(_) | Train | Hone(_) | Ponder | Work(_) | Children(_))
    }

    fn days(self) -> u8 {
        match self {
            Refuse(_) | Forgive(_) | Alone | QuitGang | QuitWarband | Work(_) | Children(_) => 0,
            Gift(..) | Wed(_) | Part(_) | Fight(_) | Follow(_) => 1,
            Steal(_) | Ask(_) | Press(_) => 2,
            Talk(_) | Rally(_) | Recruit(_) | Rob(_) | Seat => 3,
            Court(_) | Move(_) => 4,
            Feast | Join(_) => 5,
            Learn(..) | Band => 6,
            Train | Hone(_) | Raid(_) => 8,
            Ponder | Seize(_) => 10,
            Conquer(_) => 12,
        }
    }

    fn label(self) -> String {
        match self {
            Talk(_) => "Spend time with them",
            Gift(_, 1) => "Give a month’s food",
            Gift(_, n) => return format!("Give {n} months of food"),
            Court(_) => "Court them",
            Wed(_) => "Marry them",
            Refuse(_) => "Turn him away",
            Part(_) => "Part ways",
            Learn(_, t) => return format!("Learn {}", t.name()),
            Steal(_) => "Steal food",
            Fight(_) => "Fight them",
            Forgive(_) => "Let the wrong go",
            Ask(_) => "Ask forgiveness",
            Follow(_) => "Follow them",
            Rally(_) => "Ask them to follow you",
            Recruit(_) => "Ask them into your gang",
            Rob(_) => "Send the gang to rob them",
            Press(_) => "Demand protection money",
            Alone => "Follow nobody",
            Feast => "Give a feast",
            Band => "Call for sworn fighters",
            QuitGang => "Leave the gang",
            QuitWarband => "Leave the warband",
            Seat => "Go for the chief’s seat",
            Train => "Train for a fight",
            Hone(k) => return format!("Practise {}", skills::NAMES[k]),
            Ponder => "Try to work something out",
            Raid(_) => "Raid them",
            Seize(_) => "Take land",
            Conquer(_) => "Conquer them",
            Join(_) => "Ask to join them",
            Move(_) => "Move there",
            Work(Work::Hard) => "Work hard",
            Work(Work::Usual) => "Work as usual",
            Work(Work::Little) => "Work little",
            Children(true) => "Try for children",
            Children(false) => "Put off children",
        }.into()
    }
}

impl fmt::Display for Deed {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match *self {
            Gift(x, n) => write!(f, "gift {x} {n}"),
            Learn(x, t) => write!(f, "learn {x} {}", t.name()),
            Hone(k) => write!(f, "hone {}", skills::NAMES.get(k).unwrap_or(&"unknown")),
            QuitGang => write!(f, "quit gang"),
            QuitWarband => write!(f, "quit warband"),
            Children(yes) => write!(f, "children {}", if yes { "yes" } else { "no" }),
            Work(w) => write!(f, "work {}", match w { Work::Hard => "hard", Work::Usual => "usual", Work::Little => "little" }),
            Raid(t) => write!(f, "raid {t}"),
            Seize(t) => write!(f, "seize {t}"),
            Conquer(t) => write!(f, "conquer {t}"),
            Join(t) => write!(f, "join {t}"),
            Move(c) => write!(f, "move {c}"),
            other => {
                let key = match other {
                    Talk(_) => "talk", Court(_) => "court", Wed(_) => "wed", Refuse(_) => "refuse", Part(_) => "part",
                    Steal(_) => "steal", Fight(_) => "fight", Forgive(_) => "forgive", Ask(_) => "ask", Follow(_) => "follow",
                    Rally(_) => "rally", Recruit(_) => "recruit", Rob(_) => "rob", Press(_) => "press", Alone => "alone",
                    Feast => "feast", Band => "band", Seat => "seat", Train => "train", Ponder => "ponder",
                    _ => unreachable!(),
                };
                f.write_str(key)?;
                if let Some(id) = other.other() { write!(f, " {id}")?; }
                Ok(())
            }
        }
    }
}

#[derive(Debug, Default)]
pub struct Living {
    who: SimId,
    since: u32,
    spent: u8,
    work: Work,
    children: bool,
    regard: BTreeMap<SimId, f32>,
    suitors: BTreeSet<SimId>,
    before: Vec<SimId>,
    said: Option<String>,
    pub calls: bool,
    proposed: bool,
    tidings: Vec<(u32, i8, String)>,
    last: Memory,
    aims: [bool; 11],
    // These need an active tribe. Weigh them between months, never while drawing the page.
    ideas: Vec<(Tech, f64)>,
    strength: f32,
    seat: Option<(f32, f32)>,
}

#[derive(Debug, Default)]
struct Memory {
    tribe: u32,
    chief: Option<SimId>,
    family: BTreeSet<SimId>,
    grudges: BTreeSet<SimId>,
    ill: bool,
    hungry: bool,
    grown: bool,
    skills: [u8; skills::COUNT],
    knows: tech::Knowledge,
    mark: usize,
    dead: bool,
}

pub(crate) fn is(world: &World, id: SimId) -> bool {
    world.living.as_ref().is_some_and(|l| l.who == id && world.sim(id).alive)
}

pub(crate) fn left(world: &World) -> f32 {
    1.0 - world.living.as_ref().map_or(0, |l| l.spent) as f32 / 30.0
}

pub(crate) fn works(world: &World, id: SimId) -> Option<f32> {
    if !is(world, id) { return None; }
    match world.living.as_ref()?.work {
        Work::Usual => None,
        Work::Hard => Some(1.0),
        Work::Little => Some(rest::LEAST),
    }
}

fn parents(s: &Sim) -> impl Iterator<Item = SimId> {
    [s.mother, s.father, s.sire].into_iter().flatten()
}

// Spouses count as kin for sharing food. Here it is their kin by blood or upbringing that matter.
fn related(w: &World, a: &Sim, b: &Sim) -> bool {
    let ancestor = |x: &Sim, y: &Sim| x.children.contains(&y.id) || parents(y).any(|p| p == x.id || parents(w.sim(p)).any(|g| g == x.id));
    ancestor(a, b) || ancestor(b, a) || parents(a).any(|p| parents(b).any(|q| p == q))
}

pub(crate) fn puts_off(w: &World, mother: SimId) -> bool {
    let Some(l) = &w.living else { return false };
    let a = w.sim(mother);
    let mate = crate::bondage::mate(w, a);
    (mother == l.who || mate == Some(l.who)) && (!l.children || !vice::of_age(a) || mate.is_none_or(|m| !vice::of_age(w.sim(m)) || related(w, a, w.sim(m))))
}

fn could_wed(w: &World, a: &Sim, b: &Sim) -> bool {
    if !vice::of_age(a) || !vice::of_age(b) || a.is_female() == b.is_female() || related(w, a, b) || marriage::married(a, b.id) {
        return false;
    }
    let (man, woman) = if a.is_female() { (b, a) } else { (a, b) };
    let t = w.tribe_around(a.id);
    let standing = t.standing.get(&man.id).copied().unwrap_or(0.0);
    woman.partner.is_none() && [a, b].iter().all(|s| s.alive && !s.is_bound(w.month) && s.concubine_of.is_none() && !crate::ascetics::holy(w, s.id))
        && (man.partner.is_none() || marriage::may_take_wife_extra(man, t.customs[crate::culture::POLYGYNY], standing, crate::adventurers::royal_wives(w, man.id)))
}

pub(crate) fn asked(w: &mut World, man: SimId) {
    let Some(l) = &w.living else { return };
    let a = w.sim(l.who);
    if !a.is_female() || !could_wed(w, a, w.sim(man)) { return; }
    let l = w.living.as_mut().unwrap();
    if l.suitors.insert(man) {
        l.calls = true;
        l.proposed = true;
        l.tidings.push((w.month, 1, format!("{} asked to marry you", person(man))));
    }
}

fn bears(s: &Sim, id: SimId) -> bool {
    s.grudges.iter().any(|g| g.against == id)
}

fn regard(w: &World, l: &Living, x: SimId) -> f32 {
    let (a, b) = (w.sim(l.who), w.sim(x));
    let mut r = 0.2 + l.regard.get(&x).copied().unwrap_or(0.0) - 0.3 * a.infamy;
    if camp::same(w, a.id, x) { r += 0.1; }
    if social::leader_of(w, a.id) == social::leader_of(w, x) { r += 0.15; }
    if related(w, a, b) { r += 0.2; }
    if marriage::married(a, x) { r += 0.35; }
    for g in b.grudges.iter().filter(|g| g.against == a.id) { r -= g.weight; }
    r.clamp(0.0, 1.0)
}

fn feel(w: &mut World, x: SimId, by: f32) {
    let r = w.living.as_mut().unwrap().regard.entry(x).or_default();
    *r = (*r + by).clamp(-1.0, 1.0);
}

#[derive(Default)]
struct Offer {
    odds: Option<f64>,
    says: String,
    on: bool,
}

fn require(yes: bool, why: &str) -> Result<(), String> {
    if yes { Ok(()) } else { Err(why.into()) }
}

fn home(w: &World, id: SimId) -> Option<usize> {
    w.tribes.iter().position(|t| t.members.contains(&id))
}

fn gang(w: &World, id: SimId) -> Vec<SimId> {
    bosses::gang_of(w, id).into_iter().flat_map(|c| w.crews[c].members.iter().copied()).filter(|&x| {
        let s = w.sim(x);
        x != id && s.alive && s.is_adult() && !s.sits_out && !s.is_bound(w.month) && s.tribe == w.sim(id).tribe && camp::within_reach(w, id, x)
    }).collect()
}

fn camps(w: &World, t: usize, id: SimId) -> BTreeMap<usize, usize> {
    let mut camps = BTreeMap::new();
    for s in w.tribe_population(&w.tribes[t]).filter(|s| s.alive && s.is_born() && s.camp != w.sim(id).camp && w.tribes[t].cells.contains(&s.camp)) {
        *camps.entry(s.camp).or_default() += 1;
    }
    camps
}

fn duel(w: &World, a: &Sim, b: &Sim) -> f64 {
    let mut dice = ChaCha8Rng::seed_from_u64(0x4455_454c);
    let guards = crate::guards::stands(w, b.id, a.id);
    (0..200).filter(|_| !crate::combat::duel_with_backing(b, guards, a, 0.0, &mut dice)).count() as f64 / 200.0
}

fn check(w: &World, deed: Deed) -> Result<Offer, String> {
    let l = w.living.as_ref().ok_or("whose life are you living?")?;
    let id = l.who;
    let a = w.sim(id);
    require(a.alive, "your life is over")?;
    let t = home(w, id).ok_or("you have no people here")?;
    let tribe = &w.tribes[t];
    let chief = tribe.chief == Some(id);
    require(a.is_adult() || deed.young(), "you are still a child")?;
    require(l.spent + deed.days() <= DAYS, "too few days left this month")?;
    if deed.days() > 0 {
        require(!a.sits_out, "you are in no state for this")?;
        require(!a.is_bound(w.month) || deed.young(), "you are not free")?;
    }
    let mut offer = Offer::default();
    if let Some(x) = deed.other() {
        require(x != id && tribe.members.contains(&x), "choose another of your people")?;
        let b = w.sim(x);
        require(b.alive && b.is_born(), "they are not here")?;
        require(deed.young() || b.is_adult(), "they are still a child")?;
        require(deed.days() == 0 || camp::within_reach(w, id, x), "they live too far away")?;
    }
    let r = |x| regard(w, l, x) as f64;
    match deed {
        Talk(_) => offer.says = "You may grow closer.".into(),
        Gift(x, n) => {
            let from = household::owner(w, id);
            require(from != household::owner(w, x), "you already share a store")?;
            require(n > 0 && w.sim(from).store >= n as f32, "you have too little food in store")?;
        }
        Court(x) | Wed(x) => {
            let b = w.sim(x);
            require(could_wed(w, a, b), "you cannot marry each other")?;
            require(!a.is_grieving(w.month) && !b.is_grieving(w.month), "one of you is still in mourning")?;
            if deed == Wed(x) {
                let welcomes = if b.is_female() { life::accepts(b, a) } else { life::wants_to_approach(b, a) };
                let mut p = r(x) * if welcomes { 1.25 } else { 0.5 };
                if b.is_female() && a.partner.is_some() {
                    p *= marriage::accepts_cowife(tribe.standing.get(&id).copied().unwrap_or(0.0));
                }
                offer.odds = Some(if l.suitors.contains(&x) { 1.0 } else { p.min(1.0) });
                offer.says = "If you both wish it, you marry.".into();
            }
        }
        Refuse(x) => require(l.suitors.contains(&x), "he has not asked you")?,
        Part(x) => require(marriage::married(a, x), "you are not married to them")?,
        Learn(x, k) => {
            require(tech::knows(w.sim(x).knows, k) && tech::can_learn(a.knows, k), "they cannot teach you that")?;
            offer.odds = Some(tech::lesson(w, x, id, k, (r(x) - 0.3) * 0.6));
        }
        Steal(x) => {
            require(w.cfg.crime, "there is no theft here")?;
            let (_, n, seen) = crime::pickings(w, id, x).ok_or("nothing there worth stealing")?;
            offer.says = format!("Up to {n:.1} months of food, less if hidden. A {:.0}% chance of being seen.", seen * 100.0);
        }
        Fight(x) => {
            require(w.cfg.crime && !w.sim(x).sits_out, "they cannot fight you now")?;
            offer.odds = Some(duel(w, a, w.sim(x)));
            offer.says = "Your chances in two hundred trial fights. Either of you may die.".into();
        }
        Forgive(x) => require(bears(a, x), "you bear them no grudge")?,
        Ask(x) => {
            require(bears(w.sim(x), id), "they bear you no grudge")?;
            offer.odds = Some(0.7 * r(x) + 0.003 * w.sim(x).t(Trait::Generosity) as f64);
        }
        Follow(x) | Rally(x) => {
            let (f, p) = if deed == Follow(x) { (id, x) } else { (x, id) };
            require(tribe.chief != Some(f) && !w.sim(f).is_bound(w.month) && !w.sim(p).is_bound(w.month), "one of you cannot choose this tie")?;
            require(w.sim(f).patron != Some(p) && !social::would_cycle(w, f, p), "that tie would lead back to itself or is already made")?;
            if f == x {
                let loyalty = if w.sim(x).patron.is_some() { w.sim(x).t(Trait::Loyalty) as f64 / 100.0 } else { 0.0 };
                offer.odds = Some(r(x) * (1.0 - loyalty));
            }
        }
        Recruit(x) => {
            require(w.cfg.crews && w.cfg.bosses && bosses::can_order(w, id) && warbands::of(w, id).is_none(), "you cannot lead a gang")?;
            require(crews::of(w, x).is_none() && warbands::of(w, x).is_none() && !w.sim(x).is_bound(w.month) && !w.sim(x).sits_out && tribe.chief != Some(x), "they are not free to join you")?;
            require(crews::of(w, id).is_none_or(|c| w.crews[c].members.len() < bosses::GANG), "the gang is full")?;
            offer.odds = Some(((crews::readiness(w, x) + crews::trust(w, x, id)) as f64 * r(x)).clamp(0.0, 1.0));
        }
        Rob(x) | Press(x) => {
            require(bosses::gang_of(w, id).is_some() && bosses::can_order(w, id), "you have no gang to send")?;
            require(!crews::mates(w, id, x) && household::anytime(w, id) != household::anytime(w, x), "they are one of your own")?;
            require(bosses::paid_by(w, x).is_none(), "they pay for protection already")?;
            if deed == Rob(x) {
                require(gang(w, id).len() >= 2, "you need two others to go")?;
                require(bosses::hoard(w, x) > 0.0, "they have nothing to take")?;
            } else {
                require(gang(w, id).len() + 1 >= bosses::ENFORCERS, "you need a larger gang")?;
                require(tribe.chief != Some(x) && bosses::gang_of(w, x).is_none(), "they answer to nobody")?;
            }
        }
        Alone => require(a.patron.is_some() && !a.is_bound(w.month), "you have no tie you can leave")?,
        Feast => {
            let (guests, _) = patronage::could_feast(w, t, id)?;
            offer.says = format!("You can feed {} guests.", guests.len());
        }
        Band => require(w.cfg.warbands && warbands::fit(w, id) && (warbands::of(w, id).is_none() || warbands::led_by(w, id).is_some()), "you cannot lead a warband")?,
        QuitGang => require(crews::of(w, id).is_some(), "you are in no gang")?,
        QuitWarband => require(warbands::of(w, id).is_some(), "you are in no warband")?,
        Seat => {
            require(!chief, "you are chief already")?;
            if let Some(c) = tribe.chief {
                require(camp::same(w, id, c) || w.land.season_of(&tribe.cells, w.month) > camp::FAT_SEASON, "wait until the camps gather")?;
                if let Some((ours, theirs)) = l.seat {
                    offer.says = format!("Your strength is {ours:.1} against the chief’s {theirs:.1}. If you lose, it may cost your life.");
                }
            } else {
                require(!w.cfg.specialists || tribe.chiefdom, "your people have no use for a chief")?;
                require(warbands::war_party(w, id).is_some() || a.patron.is_none() && w.tribe_population(tribe).any(|s| s.alive && s.is_adult() && s.patron == Some(id)), "you need a following of your own")?;
            }
        }
        Train => require(w.cfg.war_prep, "nobody trains here")?,
        Hone(k) => require(w.cfg.skills && k < skills::FIGHTING, "choose a skill you can practise")?,
        Ponder => {
            require(!l.ideas.is_empty(), "you can think of nothing new to try")?;
            offer.odds = Some(l.ideas.iter().map(|x| x.1).sum::<f64>() / l.ideas.len() as f64);
        }
        Raid(_) | Seize(_) | Conquer(_) => {
            let (other, aim) = deed.aim().unwrap();
            let b = w.tribe_index(other).filter(|&b| b != t).ok_or("choose another people")?;
            intertribal::could_go(w, t, b, id, aim)?;
            let (ours, mut theirs) = intertribal::sides(w, t, b, id, aim, l.strength);
            if chief { theirs += crate::tribute::help(w, tribe.id, b); }
            offer.says = format!("Our strength is {ours:.1} against their {theirs:.1}.");
        }
        Join(other) => {
            let b = w.tribe_index(other).filter(|&b| b != t).ok_or("choose another people")?;
            require(!chief, "a chief stays with their people")?;
            require(intertribal::neighbours_of(w, t).contains(&b), "they live too far away")?;
            require(w.tribe_population(&w.tribes[b]).any(|s| s.alive && s.is_adult() && !s.is_bound(w.month)), "nobody can take you in")?;
        }
        Move(c) => require(camps(w, t, id).contains_key(&c), "there is no other camp of yours there")?,
        Work(work) => offer.on = work == l.work,
        Children(yes) => offer.on = yes == l.children,
    }
    Ok(offer)
}

fn adults(w: &World) -> Vec<SimId> {
    w.tribe_population(&w.tribe).filter(|s| s.alive && s.is_adult()).map(|s| s.id).collect()
}

fn at_home(w: &mut World, id: SimId, deed: Deed, offer: Offer) -> Result<String, String> {
    let yes = |w: &mut World| w.living_rng.gen_bool(offer.odds.expect("an answer"));
    let time = deed.days() as f32 / 30.0;
    Ok(match deed {
        Talk(x) | Court(x) => {
            let court = deed == Court(x);
            feel(w, x, if court { 0.13 } else { 0.07 });
            if court { format!("You courted {}", person(x)) } else { format!("You spent time with {}", person(x)) }
        }
        Gift(x, n) => {
            let from = household::owner(w, id);
            w.sim_mut(from).store -= n as f32;
            household::put(w, x, n as f32);
            feel(w, x, 0.1 * n as f32);
            format!("You gave {} {}", person(x), if n == 1 { "a month’s food".into() } else { format!("{n} months of food") })
        }
        Wed(x) => {
            if yes(w) {
                let (man, woman) = if w.sim(id).is_female() { (x, id) } else { (id, x) };
                life::wed(w, man, woman, w.sim(man).partner.is_some());
                w.living.as_mut().unwrap().suitors.clear();
                format!("You married {}", person(x))
            } else {
                format!("{} turned you down", person(x))
            }
        }
        Refuse(x) => {
            w.living.as_mut().unwrap().suitors.remove(&x);
            feel(w, x, -0.1);
            format!("You turned {} away", person(x))
        }
        Part(x) => {
            marriage::unpair(w, id, x);
            feel(w, x, -0.3);
            format!("You parted from {}", person(x))
        }
        Learn(x, k) => {
            if yes(w) {
                tech::taught(w, x, id, k);
                format!("{} taught you {}", person(x), k.name())
            } else {
                format!("You came away without learning {}", k.name())
            }
        }
        Steal(x) => match crime::rob_alone(w, id, x) {
            None => "You found nothing to carry off".into(),
            Some((food, accused)) => {
                if accused.is_some_and(|(who, _)| who == id) { feel(w, x, -0.4); }
                let end = accused.map_or_else(String::new, |(who, _)| format!(". {} was accused", person(who)));
                format!("You stole {food:.1} months of food{end}")
            }
        }
        Fight(x) => {
            let grown = adults(w);
            let grudge = violence::Grudge { against: x, weight: violence::BEATEN, cause: violence::Cause::Beaten, feud: None };
            violence::attack(w, id, x, grudge, &grown, &grown, true);
            feel(w, x, -0.5);
            if !w.sim(x).alive || w.sim(x).beaten_until > w.month { format!("You beat {}", person(x)) } else { format!("{} beat you", person(x)) }
        }
        Forgive(x) => {
            w.sim_mut(id).grudges.retain(|g| g.against != x);
            format!("You forgave {}", person(x))
        }
        Ask(x) => {
            if yes(w) {
                w.sim_mut(x).grudges.retain(|g| g.against != id);
                format!("{} forgave you", person(x))
            } else { format!("{} still holds it against you", person(x)) }
        }
        Follow(x) => {
            social::change_patron(w, id, Some(x));
            format!("You follow {}", person(x))
        }
        Alone => {
            social::change_patron(w, id, None);
            "You stand alone".into()
        }
        Rally(x) | Recruit(x) => {
            if !yes(w) {
                format!("{} said no", person(x))
            } else if deed == Rally(x) {
                social::change_patron(w, x, Some(id));
                format!("{} follows you", person(x))
            } else {
                bosses::gather(w, id, &[x], &format!("with {}", person(x)));
                format!("{} joined your gang", person(x))
            }
        }
        Rob(x) => {
            let before = w.stats.bosses.food;
            bosses::rob(w, &adults(w), id, &gang(w, id), x);
            if w.stats.bosses.food > before { feel(w, x, -0.3); }
            format!("The gang took {:.1} months of food", w.stats.bosses.food - before)
        }
        Press(x) => {
            let c = bosses::gang_of(w, id).unwrap();
            let blows = bosses::press(w, &adults(w), c, x);
            feel(w, x, -0.3);
            let outcome = if blows { "refused and came to blows" } else if bosses::paid_by(w, x) == Some(c) { "agreed to pay" } else { "refused" };
            format!("{} {outcome}", person(x))
        }
        Band => match warbands::call(w, id)? {
            0 => "Nobody would swear to follow you".into(),
            1 => "One fighter swore to follow you".into(),
            n => format!("{n} fighters swore to follow you"),
        },
        QuitGang => {
            crews::leave(w, id);
            "You left the gang".into()
        }
        QuitWarband => {
            warbands::leave(w, id);
            "You left the warband".into()
        }
        Seat => {
            politics::go_for_seat(w, id)?;
            if w.tribe.chief == Some(id) { "The seat is yours" } else { "You failed to take the seat" }.into()
        }
        Train => {
            let s = w.sim_mut(id);
            let k = &mut s.skills[skills::FIGHTING];
            *k += rest::TRAIN_GAIN * time * (1.0 - *k);
            s.starvation += rest::TRAIN_FOOD * time;
            "You practised with weapons".into()
        }
        Hone(k) => {
            skills::practise(w, id, k, time);
            format!("You practised {}", skills::NAMES[k])
        }
        Ponder => {
            let ideas = &w.living.as_ref().unwrap().ideas;
            let (k, chance) = ideas[crate::maths::pick(&mut w.living_rng, ideas.len())];
            w.stats.tinkering += 1;
            if w.living_rng.gen_bool(chance) {
                tech::invent(w, id, k);
                format!("You worked out {}", k.name())
            } else { "Nothing came of your tinkering this time".into() }
        }
        Work(work) => {
            w.living.as_mut().unwrap().work = work;
            "You chose how much to work".into()
        }
        Children(yes) => {
            w.living.as_mut().unwrap().children = yes;
            if yes { "You will try for children when you can" } else { "You will put off children" }.into()
        }
        _ => unreachable!("between tribes"),
    })
}

fn do_deed(w: &mut World, deed: Deed) -> Result<String, String> {
    let offer = check(w, deed)?;
    let l = w.living.as_ref().unwrap();
    let id = l.who;
    let t = home(w, id).unwrap();
    match deed {
        Feast => Ok(format!("You fed {} guests", patronage::feast(w, t, id)?)),
        Move(c) => {
            let head = w.sim(id).partner.filter(|_| w.sim(id).is_female()).unwrap_or(id);
            for x in intertribal::household(w, t, head) {
                w.sim_mut(x).camp = c;
            }
            Ok("You moved your household to another camp".into())
        }
        Join(other) => {
            let b = w.tribe_index(other).unwrap();
            let Some(sponsor) = intertribal::find_sponsor(w, b) else { return Ok(format!("The {} turned you away", people(other))) };
            let family = intertribal::household(w, t, id);
            intertribal::resettle_household(w, t, b, &family, sponsor);
            let camp = w.sim(sponsor).camp;
            for x in family {
                w.sim_mut(x).camp = camp;
            }
            Ok(format!("{} took you in among the {}", person(sponsor), people(other)))
        }
        Raid(_) | Seize(_) | Conquer(_) => {
            let (other, aim) = deed.aim().unwrap();
            let b = w.tribe_index(other).unwrap();
            let mark = w.chronicle.len();
            intertribal::lead(w, t, b, id, aim, l.strength)?;
            let won = w.chronicle[mark..].iter().any(|e| e.tribe == w.tribes[t].id && e.battle.as_ref().is_some_and(|b| b.won));
            w.living.as_mut().unwrap().aims[9] |= won;
            Ok(format!("You called your people against the {}", people(other)))
        }
        _ => {
            w.activate(t);
            let answer = at_home(w, id, deed, offer);
            w.activate(t);
            answer
        }
    }
}

fn settle(w: &mut World) {
    for t in 0..w.tribes.len() {
        if w.tribes[t].members.iter().any(|&x| !w.sim(x).alive) {
            w.activate(t);
            life::handle_deaths(w);
            w.activate(t);
        }
    }
    for tribe in std::mem::take(&mut w.new_tribes) { w.settle(tribe); }
    // Tribal membership is normally copied onto each person at the start of the next month.
    for t in 0..w.tribes.len() {
        let tribe = &w.tribes[t];
        for &x in &tribe.members {
            if w.sims[x as usize].tribe != tribe.id { w.sims[x as usize].tribe = tribe.id; }
        }
    }
}

pub(crate) fn act(w: &mut World, act: Act) -> Result<(), String> {
    match act {
        Act::Live(None) => w.living = None,
        Act::Live(Some(id)) => {
            require(home(w, id).is_some() && w.sim(id).is_born() && w.sim(id).alive, "there is no such living person")?;
            if w.living.as_ref().is_some_and(|l| l.who == id) { return Ok(()); }
            let mut before = Vec::new();
            if let Some(old) = w.living.take() {
                before = old.before;
                before.push(old.who);
            }
            w.living = Some(Living { who: id, since: w.month, children: true, before, ..Living::default() });
            update(w, true);
        }
        Act::Do(d) => {
            let said = do_deed(w, d)?;
            let l = w.living.as_mut().unwrap();
            l.spent += d.days();
            l.said = Some(said.clone());
            // Everyday things would crowd the births and deaths out of the story.
            if !d.everyday() { l.tidings.push((w.month, 0, said)); }
            settle(w);
            update(w, false);
        }
        _ => unreachable!(),
    }
    Ok(())
}

fn years(s: &Sim) -> u32 {
    s.age.saturating_sub(ages::BIRTH) / 12
}

fn siblings<'a>(w: &'a World, s: &'a Sim) -> impl Iterator<Item = SimId> + 'a {
    [s.mother, s.father].into_iter().flatten().flat_map(|p| w.sim(p).children.iter().copied()).filter(|&x| x != s.id)
}

fn family(w: &World, s: &Sim) -> BTreeSet<SimId> {
    [s.mother, s.father].into_iter().flatten().chain(marriage::mates(s)).chain(s.children.iter().copied()).chain(siblings(w, s))
        .filter(|&x| w.sim(x).alive && w.sim(x).is_born()).collect()
}

fn rank(w: &World, s: &Sim) -> (usize, usize, usize) {
    let mut rank = 1;
    let mut of = 0;
    let mut followers = 0;
    if let Some(t) = home(w, s.id) {
        for b in w.tribe_population(&w.tribes[t]).filter(|s| s.is_adult() && s.alive) {
            of += 1;
            rank += usize::from(b.prestige > s.prestige);
            followers += usize::from(b.patron == Some(s.id));
        }
    }
    (rank, of, followers)
}

const AIMS: [&str; 11] = [
    "Marry", "Raise a child to grow up", "Master a craft", "Learn ten techniques", "Own a house",
    "Be among the ten most respected", "Lead a gang", "Lead a warband", "Sit in the chief’s seat", "Win a war", "Reach sixty",
];

pub(crate) fn robbed(w: &mut World, victim: SimId) {
    let Some(l) = &w.living else { return };
    if w.sim(l.who).alive && (l.who == victim || household::anytime(w, l.who) == victim) {
        w.living.as_mut().unwrap().tidings.push((w.month, -1, "Someone stole from your household".into()));
    }
}

fn remember(w: &World, s: &Sim) -> Memory {
    let t = home(w, s.id).map(|i| &w.tribes[i]);
    Memory {
        tribe: t.map_or(s.tribe, |t| t.id),
        chief: t.and_then(|t| t.chief),
        family: family(w, s),
        grudges: w.population().filter(|b| b.alive && bears(b, s.id)).map(|b| b.id).collect(),
        ill: s.ill_until > w.month || s.sick.is_some(),
        hungry: s.starvation > 0.0,
        grown: s.is_adult(),
        skills: s.skills.map(|x| (10.0 * x) as u8),
        knows: s.knows,
        mark: w.chronicle.len(),
        dead: !s.alive,
    }
}

fn news(w: &World, l: &mut Living, now: &Memory) {
    let old = &l.last;
    let s = w.sim(l.who);
    let mut tell = |good, calls, line| {
        l.tidings.push((w.month, good, line));
        l.calls |= calls;
    };
    for x in old.family.difference(&now.family).copied().filter(|&x| !w.sim(x).alive) {
        tell(-1, true, format!("{} {}", person(x), petitioner::ended(w.sim(x).death)));
    }
    for &x in now.family.difference(&old.family) {
        if w.sim(x).age <= ages::BIRTH + 1 {
            tell(1, true, format!("{} was born", person(x)));
        }
    }
    for &x in now.grudges.difference(&old.grudges) {
        tell(-1, true, format!("{} bears you a grudge", person(x)));
    }
    if now.ill != old.ill {
        if now.ill { tell(-1, true, "You fell ill".into()); }
        else if s.alive { tell(1, false, "You are well again".into()); }
    }
    if now.hungry && !old.hungry { tell(-1, true, "You began to go hungry".into()); }
    if now.grown && !old.grown { tell(1, true, "You came of age".into()); }
    if now.chief != old.chief && s.alive {
        tell(0, true, now.chief.map_or_else(|| "Your people have no chief".into(), |c| format!("{} now leads your people", person(c))));
    }
    for (i, &k) in now.skills.iter().enumerate() {
        if k > old.skills[i] { tell(1, false, format!("Your {} reached {} in a hundred", skills::NAMES[i], k * 10)); }
    }
    for k in Tech::ALL {
        if tech::knows(now.knows & !old.knows, k) { tell(1, false, format!("You learned {}", k.name())); }
    }
    let ours: Vec<_> = old.family.union(&now.family).copied().chain([s.id]).collect();
    for e in w.chronicle.iter().skip(old.mark) {
        let own = [now.tribe, old.tribe].iter().any(|&t| e.tribe == t || e.battle.as_ref().is_some_and(|b| b.against == t) || e.text.contains(&people(t)));
        let war = own && e.kind == ChronicleKind::War;
        if war || own && e.rank >= 2 || ours.iter().any(|&x| e.text.contains(&person(x)) || e.fallen.contains(&x)) {
            tell(0, war, e.text.clone());
        }
    }
    if !s.alive { tell(-1, true, format!("{} {}", person(s.id), petitioner::ended(s.death))); }
}

fn update(w: &mut World, first: bool) {
    let mut l = w.living.take().unwrap();
    let id = l.who;
    let s = w.sim(id);
    let mut now = remember(w, s);
    if !first {
        news(w, &mut l, &now);
        for (peak, old) in now.skills.iter_mut().zip(l.last.skills) { *peak = (*peak).max(old); }
    }
    l.last = now;
    l.tidings.drain(..l.tidings.len().saturating_sub(60));
    if let Some(t) = home(w, id).filter(|_| s.alive) {
        let tribe = &w.tribes[t];
        l.suitors.retain(|&x| tribe.members.contains(&x) && could_wed(w, s, w.sim(x)));
        let done = [
            s.partner.is_some(), s.children.iter().any(|&x| w.sim(x).is_adult()), s.skills[..skills::FIGHTING].iter().any(|&n| n >= 0.8),
            s.knows.count_ones() >= 10, !s.homes.is_empty(), s.is_adult() && rank(w, s).0 <= 10, bosses::gang_of(w, id).is_some(),
            warbands::led_by(w, id).is_some(), tribe.chief == Some(id), false, years(s) >= 60,
        ];
        for (ever, now) in l.aims.iter_mut().zip(done) { *ever |= now; }
        w.activate(t);
        let s = w.sim(id);
        let mind = 0.5 * ((s.t(Trait::Inventiveness) / 100.0) as f64 + (s.t(Trait::Intelligence) / 100.0) as f64);
        l.ideas = tech::tinkering(w).into_iter().filter(|&(k, need)| !tech::knows(s.knows, k) && s.knows & need == need)
            .map(|(k, _)| (k, (tech::chance_of(w, mind, k) * tech::suited(w, id, k)).min(1.0))).collect();
        if w.tribe.chief == Some(id) {
            let f = social::Factions::build(w);
            l.strength = f.pos_of(id).map_or(0.0, |i| f.at_war(w, i) + warbands::sworn_strength(w, &f, i, &[]));
            f.release(w);
        } else if w.tribe.chief.is_some() {
            l.seat = politics::odds_of_seat(w, id);
        }
        w.activate(t);
    }
    w.living = Some(l);
}

pub(crate) fn month(w: &mut World) {
    let l = w.living.as_mut().unwrap();
    l.said = None;
    if l.last.dead { l.calls = false; return; }
    l.spent = 0;
    l.calls = std::mem::take(&mut l.proposed);
    for r in l.regard.values_mut() { *r *= 0.985; }
    update(w, false);
}

// ---- What the page is told ----

fn offers(w: &World, deeds: impl IntoIterator<Item = Deed>) -> String {
    list(deeds, |d| {
        let (offer, no) = match check(w, d) {
            Ok(o) => (o, None),
            Err(why) => (Offer::default(), Some(text(&why))),
        };
        format!(r#"{{"act":{},"label":{},"days":{},"odds":{},"says":{},"no":{},"on":{}}}"#,
            text(&format!("do {d}")), text(&d.label()), d.days(), or_null(offer.odds.map(|p| p * 100.0)), text(&offer.says), or_null(no), offer.on)
    })
}

fn mine(w: &World, s: &Sim) -> String {
    let mut days = Vec::new();
    if s.is_adult() { days.extend([Train, Ponder]); }
    days.extend((0..skills::FIGHTING).map(Hone));
    let mut groups = vec![("Your days", days)];
    if s.is_adult() {
        let mut ties = vec![Feast, Band];
        if w.tribe_around(s.id).chief != Some(s.id) { ties.push(Seat); }
        if s.patron.is_some() { ties.push(Alone); }
        if crews::of(w, s.id).is_some() { ties.push(QuitGang); }
        if warbands::of(w, s.id).is_some() { ties.push(QuitWarband); }
        groups.push(("Your standing", ties));
    }
    groups.push(("Work", vec![Work(Work::Hard), Work(Work::Usual), Work(Work::Little)]));
    groups.push(("Children", vec![Children(true), Children(false)]));
    list(groups, |(head, deeds)| format!(r#"{{"head":{},"list":{}}}"#, text(head), offers(w, deeds)))
}

fn together(w: &World, l: &Living, b: &Sim) -> Vec<Deed> {
    let a = w.sim(l.who);
    let x = b.id;
    let mut deeds = vec![Talk(x)];
    if household::owner(w, a.id) != household::owner(w, x) { deeds.extend([Gift(x, 1), Gift(x, 2)]); }
    deeds.extend(Tech::ALL.into_iter().filter(|&k| tech::knows(b.knows, k) && tech::can_learn(a.knows, k)).take(3).map(|k| Learn(x, k)));
    if !a.is_adult() || !b.is_adult() { return deeds; }
    if marriage::married(a, x) {
        deeds.push(Part(x));
    } else if could_wed(w, a, b) {
        if l.suitors.contains(&x) { deeds.extend([Wed(x), Refuse(x)]); }
        else { deeds.extend([Court(x), Wed(x)]); }
    }
    if bears(a, x) { deeds.push(Forgive(x)); }
    if bears(b, a.id) { deeds.push(Ask(x)); }
    if a.patron != Some(x) { deeds.push(Follow(x)); }
    if b.patron != Some(a.id) { deeds.push(Rally(x)); }
    if !crews::mates(w, a.id, x) {
        if crews::of(w, x).is_none() { deeds.push(Recruit(x)); }
        if bosses::gang_of(w, a.id).is_some() { deeds.extend([Rob(x), Press(x)]); }
        if household::anytime(w, a.id) != household::anytime(w, x) { deeds.push(Steal(x)); }
    }
    deeds.push(Fight(x));
    deeds
}

fn called(names: &Names, w: &World, id: SimId) -> String {
    text(&names.told(&person(id), w.month, None))
}

/// Their name stands above the line already.
fn described(line: &str) -> &str {
    line.split_once(": ").map_or(line, |x| x.1)
}

fn identity(w: &World, names: &Names, s: &Sim) -> String {
    format!(r#""id":{},"name":{},"woman":{},"age":{},"line":{}"#, s.id, called(names, w, s.id), s.is_female(), years(s), text(described(&petitioner::life(names, s.id, None, false).line)))
}

fn cell(s: &Sim) -> i64 {
    if s.camp == camp::NO_CAMP { -1 } else { s.camp as i64 }
}

fn around(w: &World, l: &Living, names: &Names, t: usize) -> String {
    let id = l.who;
    let s = w.sim(id);
    let groups = ["Asking for you", "Family", "Enemies", "Close to you", "Around you"];
    let mut near: Vec<_> = w.tribe_population(&w.tribes[t]).filter(|b| b.alive && b.id != id).map(|b| {
        let x = b.id;
        let r = regard(w, l, x);
        let group = if l.suitors.contains(&x) { 0 }
            else if l.last.family.contains(&x) { 1 }
            else if bears(s, x) || bears(b, id) { 2 }
            else if s.patron == Some(x) || b.patron == Some(id) || crews::mates(w, id, x) || warbands::comrades(w, id, x) || r >= 0.5 { 3 }
            else { 4 };
        (group, b, r)
    }).collect();
    near.sort_by_key(|&(g, b, r)| (g, !marriage::married(s, b.id), !camp::within_reach(w, id, b.id), !b.is_adult(), std::cmp::Reverse((r * 100.0) as u32), b.id));
    list(near.into_iter().take(30), |(g, b, r)| {
        let relation = violence::relation(w, id, b.id).map(|what| text(&format!("your {}", what.split_once(' ').map_or("", |x| x.1))));
        format!(r#"{{{},"is":{},"group":{},"regard":{:.0},"cell":{},"deeds":{}}}"#,
            identity(w, names, b), or_null(relation), text(groups[g]), 100.0 * r, cell(b), offers(w, together(w, l, b)))
    })
}

fn heirs(w: &World, s: &Sim) -> Vec<(SimId, &'static str)> {
    let mut kin = Vec::new();
    let mut seen = BTreeSet::new();
    let mut add = |x, woman, man| {
        let b = w.sim(x);
        if b.alive && b.is_born() && seen.insert(x) { kin.push((x, if b.is_female() { woman } else { man })); }
    };
    for &x in &s.children { add(x, "your daughter", "your son"); }
    if !s.children.iter().any(|&x| w.sim(x).alive && w.sim(x).is_born()) {
        for &x in &s.children {
            for &y in &w.sim(x).children { add(y, "your granddaughter", "your grandson"); }
        }
        for x in siblings(w, s) { add(x, "your sister", "your brother"); }
        for x in siblings(w, s) {
            for &y in &w.sim(x).children { add(y, "your niece", "your nephew"); }
        }
    }
    kin.truncate(8);
    kin
}

fn lives(w: &World, names: &Names) -> String {
    let mut choices = Vec::new();
    for t in &w.tribes {
        let mut young: Vec<_> = w.tribe_population(t).filter(|s| s.alive && (18..=25).contains(&years(s)) && t.chief != Some(s.id)
            && !crate::nobility::noble(w, s.id) && !specialists::is_priest(s) && !s.is_bound(w.month)).collect();
        young.sort_by_key(|s| (s.id ^ (w.month / 12)).wrapping_mul(0x9e37_79b9));
        for (i, s) in young.into_iter().take(6).enumerate() { choices.push((i, t.id, s)); }
    }
    choices.sort_by_key(|&(i, tribe, _)| (i, tribe));
    list(choices.into_iter().take(6), |(_, t, s)| format!(r#"{{{},"tribe":{t},"cell":{}}}"#, identity(w, names, s), cell(s)))
}

fn holds(w: &World, s: &Sim) -> String {
    let owner = household::anytime(w, s.id);
    let food = w.sim(owner).store + w.sim(farm::grain_keeper(w, s.id).unwrap_or(s.id)).grain;
    let need: f32 = w.tribe_population(w.tribe_around(s.id)).filter(|b| b.alive && household::anytime(w, b.id) == owner).map(|b| crate::food::need(w, b.id)).sum();
    let goods = list(Artifact::ALL.into_iter().filter(|&k| s.goods[k as usize] > 0), |k| format!("[{},{}]", text(k.name()), s.goods[k as usize]));
    let animals = list(s.herd.iter().enumerate().filter(|&(_, &n)| n > 0.0), |(i, n)| format!("[{},{n}]", text(crate::herds::NAMES[i])));
    let knows = list(Tech::ALL.into_iter().filter(|&k| tech::knows(s.knows, k)), |k| text(k.name()));
    let plots: u32 = s.fields.iter().map(|f| f.plots).sum();
    format!(r#"{{"food":{food},"lasts":{},"coin":{},"goods":{goods},"animals":{animals},"plots":{plots},"knows":{knows}}}"#, food / need.max(0.1), s.coin)
}

fn standing(w: &World, names: &Names, s: &Sim) -> String {
    let (rank, of, followers) = rank(w, s);
    let t = w.tribe_around(s.id);
    let title = if t.chief == Some(s.id) { Some(crate::statecraft::title(w, t.state.regime, s.id)) }
        else if specialists::is_priest(s) { Some("priest") }
        else if warbands::led_by(w, s.id).is_some() { Some("captain") }
        else if bosses::gang_of(w, s.id).is_some() { Some("gang leader") }
        else if crate::nobility::noble(w, s.id) { Some("noble") }
        else { None };
    format!(r#"{{"prestige":{},"rank":{rank},"of":{of},"followers":{followers},"infamy":{:.0},"title":{},"follows":{},"gang":{},"warband":{}}}"#,
        s.prestige, 100.0 * s.infamy.clamp(0.0, 1.0), or_null(title.map(text)), or_null(s.patron.map(|x| called(names, w, x))),
        or_null(crews::of(w, s.id).map(|c| w.crews[c].members.len())), or_null(warbands::of(w, s.id).map(|b| w.warbands[b].members.len())))
}

pub(crate) fn shown(w: &World) -> String {
    let names = Names::of(w, std::iter::empty());
    let Some(l) = &w.living else { return format!(r#","life":null,"lives":{}"#, lives(w, &names)) };
    let s = w.sim(l.who);
    let life = petitioner::life(&names, s.id, None, false);
    let rows = list(life.rows, |(head, lines)| format!("[{},{}]", text(head), list(lines, |s| text(&s))));
    let over = or_null((!s.alive).then(|| {
        let next = list(heirs(w, s), |(id, what)| format!(r#"{{{},"is":{}}}"#, identity(w, &names, w.sim(id)), text(what)));
        format!(r#"{{"month":{},"how":{},"heirs":{next}}}"#, s.died, text(petitioner::ended(s.death)))
    }));
    let before = list(&l.before, |&id| {
        let old = w.sim(id);
        format!(r#"{{"name":{},"how":{}}}"#, called(&names, w, id), text(if old.alive { "still living" } else { petitioner::ended(old.death) }))
    });
    let hunger = (s.starvation / s.starvation_limit()).clamp(0.0, 1.0);
    let body = format!(r#"{{"hunger":{hunger},"fed":{},"ill":{},"hurt":{},"with_child":{}}}"#, hunger == 0.0, s.ill_until > w.month || s.sick.is_some(), s.beaten_until > w.month, s.carrying.is_some());
    use Trait::*;
    let traits = list([Strength, Dexterity, Constitution, Intelligence, Attractiveness, Ambition, Generosity, Loyalty, Inventiveness], |k| format!("[{},{:.0}]", text(k.name()), s.t(k).clamp(0.0, 100.0)));
    let skills = list(skills::NAMES.iter().zip(s.skills), |(k, n)| format!("[{},{:.1}]", text(k), n * 100.0));
    let (mut deeds, mut near, mut nations, mut places) = ("[]".to_string(), "[]".to_string(), "[]".to_string(), "[]".to_string());
    if let Some(t) = home(w, s.id).filter(|_| s.alive) {
        deeds = mine(w, s);
        near = around(w, l, &names, t);
        if s.is_adult() {
            nations = list(intertribal::neighbours_of(w, t), |b| {
                let other = &w.tribes[b];
                let id = other.id;
                let says = format!("{} people", w.tribe_population(other).count());
                format!(r#"{{"id":{id},"name":{},"says":{},"deeds":{}}}"#, text(&other.name), text(&says), offers(w, [Raid(id), Seize(id), Conquer(id), Join(id)]))
            });
            places = list(camps(w, t, s.id), |(c, n)| format!(r#"{{"cell":{c},"says":"{n} people live here","deeds":{}}}"#, offers(w, [Move(c)])));
        }
    }
    let aims = list(AIMS.into_iter().zip(l.aims), |(a, done)| format!("[{},{done}]", text(a)));
    let told = |s: &str, m| text(&names.told(s, m, None));
    let tidings = list(l.tidings.iter().rev().take(60), |(m, good, line)| format!("[{m},{good},{}]", told(line, *m)));
    format!(r#","lives":[],"life":{{"who":{},"name":{},"woman":{},"age":{},"tribe":{},"cell":{},"since":{},"line":{},"rows":{},"over":{},"before":{},"days":{},"most_days":{},"calls":{},"said":{},"body":{},"traits":{},"skills":{},"holds":{},"standing":{},"deeds":{},"people":{},"peoples":{},"gods":[],"places":{},"aims":{},"tidings":{}}}"#,
        s.id, called(&names, w, s.id), s.is_female(), years(s), l.last.tribe, cell(s), l.since, text(described(&life.line)), rows, over, before, DAYS - l.spent, DAYS, l.calls,
        or_null(l.said.as_ref().map(|x| told(x, w.month))), body, traits, skills, holds(w, s), standing(w, &names, s), deeds, near, nations, places, aims, tidings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::god::{self, Command};
    use crate::sim::{DeathCause, Sex};
    use crate::world::Config;

    fn small() -> Config {
        Config { capacity: 75.0, grid: 6, across_km: 32.0, founding_tribes: 2, farming_tribes: 2, years: 60, ..Config::default() }
    }

    fn now(w: &mut World, a: Act) -> Option<String> {
        god::ordain(w, &[Command { month: w.month, act: a }]);
        god::between(w);
        w.god.deeds.last().unwrap().refused.clone()
    }

    fn play(w: &mut World, id: SimId) {
        assert_eq!(now(w, Act::Live(Some(id))), None);
    }

    fn do_now(w: &mut World, d: Deed) {
        assert_eq!(now(w, Act::Do(d)), None, "{d}");
        assert!(w.between_months());
    }

    fn world() -> (World, Vec<SimId>) {
        let mut w = World::new(small(), 3);
        let m = w.tribes[0].members.clone();
        let c = w.tribes[0].cells[0];
        for &x in &m {
            let s = w.sim_mut(x);
            s.camp = c;
            s.age = 260;
        }
        (w, m)
    }

    #[test]
    fn a_life_can_be_run_again() {
        let mut w = World::new(small(), 3);
        for _ in 0..25 { w.step(); }
        let id = w.population().find(|s| vice::of_age(s) && !s.sits_out).unwrap().id;
        play(&mut w, id);
        for d in [Work(Work::Hard), Hone(0), Train, Children(false)] { do_now(&mut w, d); }
        for _ in 0..38 {
            w.step();
            if check(&w, Band).is_ok() { do_now(&mut w, Band); }
        }
        let story: String = w.god.commands().iter().map(|c| format!("{c}\n")).collect();
        let mut again = World::new(small(), 3);
        god::ordain(&mut again, &god::read(&story).unwrap());
        w.step();
        while again.month < w.month { again.step(); }
        assert_eq!(again.fingerprint(), w.fingerprint());
        assert_eq!(shown(&again), shown(&w));
    }

    #[test]
    fn nobody_takes_a_wife_steals_or_strikes_or_goes_for_the_seat_for_you() {
        let mut w = World::new(small(), 3);
        let id = w.tribes[0].members[0];
        assert!(!w.sim(id).is_female());
        play(&mut w, id);
        for _ in 0..60 {
            w.step();
            let s = w.sim(id);
            assert_eq!((s.partner, s.thefts, s.attacks), (None, 0, 0));
            assert!(!w.chronicle.iter().any(|e| e.text.starts_with(&format!("{} challenged", person(id)))));
            if !s.alive { break; }
        }
        assert_eq!(w.month, 60);
    }

    #[test]
    fn days_are_spent_and_come_back() {
        let (mut w, m) = world();
        play(&mut w, m[0]);
        for d in [Train, Hone(1), Talk(m[1]), Follow(m[1])] { do_now(&mut w, d); }
        assert_eq!(w.living.as_ref().unwrap().spent, DAYS);
        assert!((left(&w) - 1.0 / 3.0).abs() < 1e-6);
        assert!(now(&mut w, Act::Do(Talk(m[1]))).is_some());
        w.step();
        assert_eq!(left(&w), 1.0);
        assert!(w.living.as_ref().unwrap().said.is_none());
    }

    #[test]
    fn a_theft_takes_food() {
        let (mut w, m) = world();
        let (id, x) = (m[0], m[1]);
        w.sim_mut(x).store = 20.0;
        w.sim_mut(id).starvation = 0.5;
        play(&mut w, id);
        do_now(&mut w, Steal(x));
        assert!(w.stats.food_stolen > 0.0 && w.sim(id).starvation < 0.5);
        assert_eq!(w.sim(id).thefts, 1);
    }

    #[test]
    fn a_gang_can_be_gathered_and_sent() {
        let (mut w, m) = world();
        let id = m[0];
        play(&mut w, id);
        for &x in &m[1..5] {
            w.sim_mut(x).patron = Some(id);
            w.sim_mut(x).traits.set(Trait::Loyalty, 100.0);
            feel(&mut w, x, 1.0);
            do_now(&mut w, Recruit(x));
        }
        let x = m[5];
        w.sim_mut(x).store = 30.0;
        do_now(&mut w, Rob(x));
        assert_eq!(w.stats.bosses.jobs, 1);
        assert!(w.sim(x).store < 30.0);
    }

    #[test]
    fn the_chief_can_be_challenged() {
        let (mut w, m) = world();
        w.tribes[0].chief = Some(m[1]);
        play(&mut w, m[0]);
        do_now(&mut w, Seat);
        assert_eq!(w.stats.challenges, 1);
        w.step();
    }

    #[test]
    fn a_warband_raids_and_a_chief_goes_to_war() {
        for chief in [false, true] {
            let mut w = (1..=20).map(|seed| World::new(small(), seed)).find(|w| !intertribal::neighbours_of(w, 0).is_empty()).unwrap();
            let m = w.tribes[0].members.clone();
            let id = m[0];
            let c = w.tribes[0].cells[0];
            for &x in &m { w.sim_mut(x).camp = c; w.sim_mut(x).age = 260; }
            if chief {
                w.tribes[0].chief = Some(id);
            } else {
                w.activate(0);
                warbands::form(&mut w, id, &m[1..5]);
                w.activate(0);
            }
            play(&mut w, id);
            let d = if chief { Conquer(w.tribes[1].id) } else { Raid(w.tribes[1].id) };
            assert!(check(&w, d).unwrap().says.contains("against"));
            do_now(&mut w, d);
            assert_eq!(w.stats.attacks, 1);
            if !chief { assert_eq!(w.stats.warbands.warband_raids, 1); }
            w.step();
        }
    }

    #[test]
    fn another_people_can_take_a_household_in() {
        let (mut w, m) = world();
        let (a, b) = (m[0], m[1]);
        w.sim_mut(a).sex = Sex::Female;
        w.sim_mut(b).sex = Sex::Male;
        marriage::marry(&mut w, b, a);
        let to = intertribal::neighbours_of(&w, 0)[0];
        for x in w.tribes[to].members.clone() {
            w.sim_mut(x).traits.set(Trait::Generosity, 100.0);
            w.sim_mut(x).traits.set(Trait::KinPreference, 0.0);
        }
        let tribe = w.tribes[to].id;
        play(&mut w, a);
        do_now(&mut w, Join(tribe));
        for x in [a, b] {
            assert_eq!(home(&w, x), Some(to));
            assert_eq!(w.sim(x).tribe, tribe);
        }
        assert!(marriage::married(w.sim(a), b));
        w.step();
        json(&w);
    }

    #[test]
    fn a_wife_can_move_the_whole_household() {
        let (mut w, m) = world();
        let (a, b) = (m[0], m[1]);
        w.sim_mut(a).sex = Sex::Female;
        w.sim_mut(b).sex = Sex::Male;
        let c = w.tribes[0].cells[1];
        for &x in &m[5..] { w.sim_mut(x).camp = c; }
        marriage::marry(&mut w, b, a);
        play(&mut w, a);
        do_now(&mut w, Move(c));
        w.activate(0);
        camp::settle_members(&mut w);
        w.activate(0);
        assert_eq!((w.sim(a).camp, w.sim(b).camp), (c, c));
    }

    #[test]
    fn a_suitor_waits_and_kin_and_children_are_never_offered() {
        let (mut w, m) = world();
        let (a, b) = (m[0], m[1]);
        w.sim_mut(a).sex = Sex::Female;
        w.sim_mut(b).sex = Sex::Male;
        play(&mut w, a);
        for age in [ages::ADULT, ages::BIRTH + 18 * 12 - 1, 260] {
            w.sim_mut(b).age = age;
            if age == 260 { w.sim_mut(b).father = Some(m[2]); w.sim_mut(a).father = Some(m[2]); }
            asked(&mut w, b);
            assert!(!w.living.as_ref().unwrap().calls);
            let deeds = together(&w, w.living.as_ref().unwrap(), w.sim(b));
            assert!(!deeds.contains(&Wed(b)) && !deeds.contains(&Court(b)));
            assert!(now(&mut w, Act::Do(Wed(b))).is_some());
        }
        w.sim_mut(b).father = None;
        asked(&mut w, b);
        assert!(w.living.as_ref().unwrap().calls && w.sim(a).partner.is_none());
        do_now(&mut w, Refuse(b));
        assert!(w.sim(a).partner.is_none());
        asked(&mut w, b);
        assert_eq!(check(&w, Wed(b)).unwrap().odds, Some(1.0));
        do_now(&mut w, Wed(b));
        assert_eq!(w.sim(a).partner, Some(b));
        do_now(&mut w, Children(false));
        assert!(puts_off(&w, a));
        do_now(&mut w, Children(true));
        assert!(!puts_off(&w, a));
        w.sim_mut(b).age = ages::ADULT;
        assert!(puts_off(&w, a));
    }

    fn json(w: &World) -> String {
        let view = format!("{{{}}}", &shown(w)[1..]);
        assert_eq!(crate::live::tests::json_error(&view), None);
        view
    }

    #[test]
    fn a_child_can_live_on_after_you() {
        let (mut w, m) = world();
        let (a, b) = (m[0], m[1]);
        w.sim_mut(a).children.push(b);
        w.sim_mut(b).mother = Some(a);
        w.sim_mut(b).age = 90;
        play(&mut w, a);
        w.kill(a, DeathCause::OldAge);
        settle(&mut w);
        month(&mut w);
        assert!(w.living.as_ref().unwrap().calls);
        assert!(json(&w).contains(&format!(r#""heirs":[{{"id":{b},"#)));
        for _ in 0..5 {
            w.step();
            assert!(!w.living.as_ref().unwrap().calls);
        }
        assert_eq!(w.month, 5);
        play(&mut w, b);
        assert!(json(&w).contains(r#""before":[{"name":"#));
        assert!(check(&w, Train).is_err());
        do_now(&mut w, Hone(1));
    }

    // The names at the first level of one object, after json_error has checked the syntax.
    fn keys(object: &str) -> String {
        let (mut depth, mut start, mut escaped) = (0, None, false);
        let mut names = Vec::new();
        for (i, c) in object.char_indices() {
            if let Some(a) = start {
                if !escaped && c == '"' {
                    if depth == 1 && object[i + 1..].starts_with(':') { names.push(&object[a..i]); }
                    start = None;
                }
                escaped = !escaped && c == '\\';
            } else {
                match c {
                    '"' => start = Some(i + 1),
                    '{' => depth += 1,
                    '}' if depth == 1 => break,
                    '}' => depth -= 1,
                    _ => {}
                }
            }
        }
        names.join(" ")
    }

    #[test]
    fn the_page_tells_the_truth_about_every_deed() {
        let start = || {
            let (mut w, m) = world();
            w.sim_mut(m[1]).store = 12.0;
            play(&mut w, m[0]);
            w
        };
        let (w, _) = world();
        assert!(json(&w).starts_with(r#"{"life":null,"lives":["#));
        let w = start();
        let view = json(&w);
        let fields = "who name woman age tribe cell since line rows over before days most_days calls said body traits skills holds standing deeds people peoples gods places aims tidings";
        assert_eq!(keys(view.split_once(r#""life":"#).unwrap().1), fields);
        assert_eq!(keys(view.split_once(r#""body":"#).unwrap().1), "hunger fed ill hurt with_child");
        assert_eq!(keys(view.split_once(r#""standing":"#).unwrap().1), "prestige rank of followers infamy title follows gang warband");
        assert_eq!(keys(view.split_once(r#""holds":"#).unwrap().1), "food lasts coin goods animals plots knows");
        assert_eq!(keys(view.split_once(r#""people":["#).unwrap().1), "id name woman age line is group regard cell deeds");
        assert_eq!(keys(view.split_once(r#""list":["#).unwrap().1), "act label days odds says no on");
        let mut tried = [0; 2];
        for part in view.split(r#""act":""#).skip(1) {
            let command = part.split('"').next().unwrap();
            let allowed = part.split_once(r#""no":"#).unwrap().1.starts_with("null");
            let mut w = start();
            let c: Command = format!("m0 {command}").parse().unwrap();
            assert_eq!(format!("y0 {command}"), c.to_string());
            let refused = now(&mut w, c.act);
            assert_eq!(refused.is_none(), allowed, "{command}: {refused:?}");
            tried[allowed as usize] += 1;
        }
        assert!(tried.into_iter().all(|n| n > 0));
    }
}
