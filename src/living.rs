//! One person's share of the month. What they choose to do comes out of their work.
//! The page asks the same question as a command does, before a day or a die is spent.

use crate::chronicle::{list, or_null, text};
use crate::genes::Trait;
use crate::god::Act;
use crate::intertribal;
use crate::{belief, guilds, herds, homes, market, money, pantheon, roles, taverns, trade, worth};
use crate::world::Aim;
use crate::politics::Policy;
mod abroad;
pub(crate) use abroad::{asked as foreign_offer, demanded};
mod bout;
mod moments;
pub(crate) use moments::betrayed;
mod visit;
mod ground;
pub(crate) use ground::{meet, scene};
mod rule;
pub(crate) use rule::{defied, orders};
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
const TEMPLE: [Deed; 6] = [TempleGift, Blessing, Tax, Exempt, Plunder, Penance];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Work {
    Hard,
    #[default]
    Usual,
    Little,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    Visit(usize), Return,
    Challenge(SimId), Strike, Heavy, Guard, Yield, Spare, Kill,
    RaiseArmy, Disband,
    Hire, CancelHire, Company,
    Escape, SellSelf,
    Cap, Lift,
    Persecute, Tolerate,
    TempleGift, Blessing, Tax, Exempt, Plunder, Penance,
    Withhold, Swear, RefuseMarch, March,
    Stand, Vote(bool),
    Sail, BreakAway,
    Hear(bool), Guilty(u32), Repay(u32), Acquit(u32),
    Peace(u32), Breach(u32), Free(u32), Defy(u32), Submit(u32), Match(u32, SimId, SimId), Decline(u32, bool),
    Heir(Option<SimId>), Call, Share(Policy), Dues(u32), Tribute(u32), BuyOff(SimId), Face(SimId), Ignore(SimId), Triumph(SimId, bool), Honor(SimId),
    Talk(SimId), Gift(SimId, u32), Court(SimId), Wed(SimId), Refuse(SimId), Part(SimId),
    Learn(SimId, Tech), Steal(SimId), Fight(SimId), Forgive(SimId), Ask(SimId), Beg(SimId), Mend(SimId, SimId), Back(SimId, SimId),
    Follow(SimId), Rally(SimId), Recruit(SimId), Rob(SimId), Press(SimId),
    Pray(u32), Adopt(u32), Leave(u32), Give(u32), Priest, Resign,
    Build, House(usize), Clear, Sow, Tame, Slaughter(usize),
    Tend(SimId), Make(Artifact), Buy(SimId, Ware), Sell(SimId, Ware), Guild, Depart, Drink, Play,
    Alone, Feast, Band, QuitGang, QuitWarband, Seat, Train, Hone(usize), Ponder,
    Raid(u32), Seize(u32), Conquer(u32), Demand(u32), Join(u32), Move(usize), Work(Work), Children(bool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ware {
    Food,
    Goods(Artifact),
    Animal(usize),
}

impl Ware {
    fn name(self) -> &'static str {
        match self {
            Self::Food => "food",
            Self::Goods(a) => a.name(),
            Self::Animal(k) => herds::NAMES.get(k).unwrap_or(&"unknown"),
        }
    }

    fn read(word: &str) -> Result<Self, String> {
        std::iter::once(Self::Food).chain(Artifact::ALL.map(Self::Goods)).chain((0..herds::SPECIES).map(Self::Animal))
            .find(|w| w.name() == word).ok_or_else(|| "what goods?".into())
    }
}

use Deed::*;

impl Deed {
    pub(crate) fn read(words: &[&str], technique: fn(&str) -> Option<Tech>) -> Result<Self, String> {
        let number = |s: &str| s.parse::<u32>().map_err(|_| format!("expected a number in place of {s}"));
        Ok(match words {
            ["raise", "army"] => RaiseArmy,
            ["disband", "army"] => Disband,
            ["escape"] => Escape,
            ["sell", "myself"] => SellSelf,
            ["hire", "soldiers"] => Hire,
            ["cancel", "hire"] => CancelHire,
            ["hire", "company"] => Company,
            ["cap", "grain"] => Cap,
            ["lift", "cap"] => Lift,
            ["persecute"] => Persecute,
            ["stop", "persecution"] => Tolerate,
            ["give", "temple"] => TempleGift,
            ["ask", "blessing"] => Blessing,
            ["tax", "temple"] => Tax,
            ["exempt", "temple"] => Exempt,
            ["seize", "temple"] => Plunder,
            ["penance"] => Penance,
            ["sail"] => Sail,
            ["break", "away"] => BreakAway,
            ["stand"] => Stand,
            ["vote", "yes"] => Vote(true),
            ["vote", "no"] => Vote(false),
            ["refuse", "oath"] => Withhold,
            ["refuse", "march"] => RefuseMarch,
            ["march"] => March,
            ["swear"] => Swear,
            ["hear", "custom"] => Hear(false),
            ["hear", "myself"] => Hear(true),
            ["guilty", n] => Guilty(number(n)?),
            ["repay", n] => Repay(number(n)?),
            ["acquit", n] => Acquit(number(n)?),
            ["peace", t] => Peace(number(t)?),
            ["breach", t] => Breach(number(t)?),
            ["free", t] => Free(number(t)?),
            ["defy", t] => Defy(number(t)?),
            ["submit", t] => Submit(number(t)?),
            ["match", t, x, y] => Match(number(t)?, number(x)?, number(y)?),
            ["decline", kind @ ("peace" | "match"), t] => Decline(number(t)?, *kind == "match"),
            ["heir", "nobody"] => Heir(None),
            ["heir", x] => Heir(Some(number(x)?)),
            ["triumph", x] => Triumph(number(x)?, true),
            ["refuse", "triumph", x] => Triumph(number(x)?, false),
            ["honor", x] => Honor(number(x)?),
            ["call"] => Call,
            ["share", p] => Share(Policy::ALL.into_iter().find(|k| k.name() == *p).ok_or("how should food be shared?")?),
            ["buy-off", x] => BuyOff(number(x)?),
            ["face", x] => Face(number(x)?),
            ["ignore", x] => Ignore(number(x)?),
            ["dues", n] => Dues(number(n)?),
            ["tribute", n] => Tribute(number(n)?),
            ["tend", x] => Tend(number(x)?),
            ["talk", x] => Talk(number(x)?),
            ["gift", x, n] => Gift(number(x)?, number(n)?),
            ["court", x] => Court(number(x)?),
            ["wed", x] => Wed(number(x)?),
            ["refuse", x] => Refuse(number(x)?),
            ["part", x] => Part(number(x)?),
            ["learn", x, words @ ..] => Learn(number(x)?, technique(&words.join(" ")).ok_or("what would you learn?")?),
            ["steal", x] => Steal(number(x)?),
            ["visit", c] => Visit(number(c)? as usize),
            ["return"] => Return,
            ["challenge", x] => Challenge(number(x)?),
            ["strike"] => Strike, ["heavy"] => Heavy, ["guard"] => Guard,
            ["yield"] => Yield, ["spare"] => Spare, ["kill"] => Kill,
            ["fight", x] => Fight(number(x)?),
            ["forgive", x] => Forgive(number(x)?),
            ["ask", x] => Ask(number(x)?),
            ["mend", x, y] => Mend(number(x)?, number(y)?),
            ["back", x, y] => Back(number(x)?, number(y)?),
            ["beg", x] => Beg(number(x)?),
            ["follow", x] => Follow(number(x)?),
            ["rally", x] => Rally(number(x)?),
            ["recruit", x] => Recruit(number(x)?),
            ["rob", x] => Rob(number(x)?),
            ["press", x] => Press(number(x)?),
            ["pray", g] => Pray(number(g)?),
            ["adopt", g] => Adopt(number(g)?),
            ["leave", g] => Leave(number(g)?),
            ["offer", g] => Give(number(g)?),
            ["priest"] => Priest,
            ["resign"] => Resign,
            ["build"] => Build,
            ["house", c] => House(number(c)? as usize),
            ["clear"] => Clear,
            ["sow"] => Sow,
            ["tame"] => Tame,
            ["slaughter", k @ ..] => Slaughter(herds::NAMES.iter().position(|&s| s == k.join(" ")).ok_or("which animal?")?),
            ["make", a @ ..] => Make(Artifact::ALL.into_iter().find(|k| k.name() == a.join(" ")).ok_or("what would you make?")?),
            ["buy", x, a @ ..] => Buy(number(x)?, Ware::read(&a.join(" "))?),
            ["sell", x, a @ ..] => Sell(number(x)?, Ware::read(&a.join(" "))?),
            ["guild"] => Guild,
            ["depart"] => Depart,
            ["drink"] => Drink,
            ["play"] => Play,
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
            ["demand", t] => Demand(number(t)?),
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
            Tend(x) | Talk(x) | Gift(x, _) | Court(x) | Wed(x) | Refuse(x) | Part(x) | Learn(x, _) | Steal(x) | Fight(x) | Challenge(x)
            | Forgive(x) | Ask(x) | Beg(x) | Mend(x, _) | Back(x, _) | Follow(x) | Rally(x) | Recruit(x) | Rob(x) | Press(x) | Buy(x, _) | Sell(x, _) => Some(x),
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
        matches!(self, Escape | Talk(_) | Gift(..) | Beg(_) | Learn(..) | Hone(_) | Work(_) | Children(_))
    }

    fn everyday(self) -> bool {
        matches!(self, Talk(_) | Gift(..) | Beg(_) | Court(_) | Train | Hone(_) | Ponder | Pray(_) | Give(_) | Make(_) | Buy(..) | Sell(..) | Drink | Play | Work(_) | Children(_))
    }

    fn days(self) -> u8 {
        match self {
            Visit(_) | Return | Strike | Heavy | Guard | Yield | Spare | Kill => 0,
            RaiseArmy | Disband => 0,
            Hire | CancelHire | Company | Escape | SellSelf => 0,
            Cap | Lift => 0,
            Persecute | Tolerate => 0,
            TempleGift | Blessing | Tax | Exempt | Plunder | Penance => 0,
            Sail | BreakAway => 0,
            Stand | Vote(_) => 0,
            Withhold | Swear | RefuseMarch | March => 0,
            Peace(_) | Breach(_) | Free(_) | Defy(_) | Submit(_) | Match(..) | Decline(..) => 0,
            Hear(_) | Guilty(_) | Repay(_) | Acquit(_) => 0,
            Face(_) => 3,
            Triumph(..) | Honor(_) | Heir(_) | Call | BuyOff(_) | Ignore(_) | Share(_) | Dues(_) | Tribute(_) | Leave(_) | Depart => 0,
            Give(_) | Buy(..) | Sell(..) | Drink | Beg(_) | Back(..) => 1,
            Mend(..) => 3,
            Pray(_) | Slaughter(_) | Play => 2,
            Adopt(_) | Guild => 3,
            Make(a) if a.is_heavy() => 10,
            Priest | Resign | Make(_) => 6,
            Build | House(_) | Clear | Sow | Tame => 10,
            Refuse(_) | Forgive(_) | Alone | QuitGang | QuitWarband | Work(_) | Children(_) => 0,
            Gift(..) | Wed(_) | Part(_) | Fight(_) | Challenge(_) | Follow(_) => 1,
            Steal(_) | Ask(_) | Press(_) => 2,
            Talk(_) | Rally(_) | Recruit(_) | Rob(_) | Seat => 3,
            Court(_) | Move(_) | Tend(_) => 4,
            Feast | Demand(_) | Join(_) => 5,
            Learn(..) | Band => 6,
            Train | Hone(_) | Raid(_) => 8,
            Ponder | Seize(_) => 10,
            Conquer(_) => 12,
        }
    }

    fn label(self, w: &World) -> String {
        if let Guilty(n) | Acquit(n) = self && let Some(words) = w.living.as_ref().and_then(|l| l.cases.label(n, self == Guilty(n))) {
            return format!("Case {n} · {words}");
        }
        match self {
            RaiseArmy => "Raise a standing army",
            Disband => "Send the army home",
            Escape => "Try to escape",
            SellSelf => "Sell yourself for food",
            CancelHire => "Call off the band",
            Hire => "Hire soldiers for your next attack",
            Company => "Take a company into your pay",
            Cap => "Set a price cap on grain",
            Lift => "Lift the price cap on grain",
            Persecute => "Persecute those of other faiths",
            Tolerate => "End the persecution",
            TempleGift => "Make a gift to the temple",
            Blessing => "Ask the priests to bless your rule",
            Tax => "Tax the priests",
            Exempt => "Restore the priests’ exemption",
            Plunder => "Carry off the temple’s wealth",
            Penance => "Submit to the priests",
            Sail => "Send households over the sea",
            BreakAway => "Break with your mother people",
            Stand => "Stand for magistrate at the next assembly",
            Vote(true) => "Vote for war at the next assembly",
            Vote(false) => "Vote against war at the next assembly",
            Withhold => "Refuse the oath to the next ruler",
            RefuseMarch => "Refuse the next march",
            March => "Answer the call after all",
            Swear => "Swear to your ruler",
            Triumph(x, true) => return format!("Let {} come home in triumph", w.sim(x).name),
            Triumph(x, false) => return format!("Refuse {} a triumph", w.sim(x).name),
            Honor(x) => return format!("Honor {} for life", w.sim(x).name),
            Heir(Some(x)) => return format!("Name {} as heir", w.sim(x).name),
            Heir(None) => "Take back your nomination",
            Call => "Call people up to work",
            BuyOff(x) => return format!("Buy off {}", w.sim(x).name),
            Face(x) => return format!("Face {}", w.sim(x).name),
            Ignore(x) => return format!("Let {} be", w.sim(x).name),
            Share(Policy::Merit) => "Each keeps what they gather",
            Share(Policy::Equal) => "Share according to what each lacks",
            Share(Policy::Need) => "Feed children and expectant mothers first",
            Share(Policy::KinFirst) => "Feed kin and followers first",
            Hear(false) => "Always leave cases to custom",
            Hear(true) => "Hear cases myself",
            Guilty(n) => return format!("Case {n} · Find guilty and follow custom"),
            Repay(n) => return format!("Case {n} · Guilty, give back what was taken"),
            Acquit(n) => return format!("Case {n} · Let them go"),
            Peace(_) => "Swear peace",
            Breach(_) => "Break the treaty",
            Free(_) => "Release them from tribute",
            Defy(_) => "Stop paying tribute",
            Submit(_) => "Give in and pay them tribute",
            Match(_, x, y) => return format!("Marry {} ({}) and {} ({})", w.sim(x).name, years(w.sim(x)), w.sim(y).name, years(w.sim(y))),
            Decline(_, true) => "Decline the marriage",
            Decline(_, false) => "Decline the treaty",
            Dues(n) => return format!("Ask {n}% in dues"),
            Tribute(n) => return format!("Ask {n}% from tributaries"),
            Pray(_) => "Pray",
            Adopt(_) => "Take up this faith",
            Give(_) => "Offer food",
            Leave(_) => "Give up this god",
            Priest => "Ask to serve as priest",
            Resign => "Leave the priesthood",
            Build => "Work on your house",
            House(_) => "Move into your other house",
            Clear => "Clear a plot",
            Sow => "Sow your fields",
            Tame => "Try to tame a herd",
            Slaughter(k) => return format!("Slaughter one of your {}", herds::NAMES[k]),
            Tend(_) => "Tend them through their illness",
            Make(a) => return format!("Make {}", a.name()),
            Buy(_, a) => return format!("Buy {}", a.name()),
            Sell(_, a) => return format!("Sell {}", a.name()),
            Guild => "Ask to join the craft guild",
            Depart => "Leave the craft guild",
            Drink => "Have a beer",
            Play => "Play for stakes",
            Talk(_) => "Spend time with them",
            Gift(_, 1) => "Give a month’s food",
            Gift(_, n) => return format!("Give {n} months of food"),
            Mend(x, y) => return format!("Ask {} to make peace with {}", w.sim(x).name, w.sim(y).name),
            Back(x, _) => return format!("Take {}’s side", w.sim(x).name),
            Beg(_) => "Ask them for food",
            Court(_) => "Court them",
            Wed(_) => "Marry them",
            Refuse(_) => "Turn him away",
            Part(_) => "Part ways",
            Learn(_, t) => return format!("Learn {}", t.name()),
            Steal(_) => "Steal food",
            Visit(_) => "Visit camp", Return => "Walk home",
            Challenge(_) => "Challenge them", Strike => "Strike", Heavy => "Strike hard",
            Guard => "Guard", Yield => "Yield", Spare => "Spare them", Kill => "Kill them",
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
            Seat => "Go for the seat",
            Train => "Train for a fight",
            Hone(k) => return format!("Practise {}", skills::NAMES[k]),
            Ponder => "Try to work something out",
            Raid(_) => "Raid them",
            Seize(_) => "Take land",
            Conquer(_) => "Conquer them",
            Demand(_) => "Demand tribute",
            Join(_) => "Ask to join them",
            Move(c) => return crate::starts::place(w, c).map_or("Move there".into(), |n| format!("Move to {n}")),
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
            RaiseArmy => write!(f, "raise army"),
            Disband => write!(f, "disband army"),
            Escape => write!(f, "escape"),
            SellSelf => write!(f, "sell myself"),
            CancelHire => write!(f, "cancel hire"),
            Hire => write!(f, "hire soldiers"),
            Company => write!(f, "hire company"),
            Cap => write!(f, "cap grain"),
            Lift => write!(f, "lift cap"),
            Persecute => write!(f, "persecute"),
            Tolerate => write!(f, "stop persecution"),
            TempleGift => write!(f, "give temple"),
            Blessing => write!(f, "ask blessing"),
            Tax => write!(f, "tax temple"),
            Exempt => write!(f, "exempt temple"),
            Plunder => write!(f, "seize temple"),
            Penance => write!(f, "penance"),
            Sail => write!(f, "sail"),
            BreakAway => write!(f, "break away"),
            Stand => write!(f, "stand"),
            Vote(true) => write!(f, "vote yes"),
            Vote(false) => write!(f, "vote no"),
            Withhold => write!(f, "refuse oath"),
            RefuseMarch => write!(f, "refuse march"),
            March => write!(f, "march"),
            Swear => write!(f, "swear"),
            Hear(true) => write!(f, "hear myself"),
            Hear(false) => write!(f, "hear custom"),
            Guilty(n) => write!(f, "guilty {n}"),
            Repay(n) => write!(f, "repay {n}"),
            Acquit(n) => write!(f, "acquit {n}"),
            Peace(t) => write!(f, "peace {t}"),
            Breach(t) => write!(f, "breach {t}"),
            Free(t) => write!(f, "free {t}"),
            Defy(t) => write!(f, "defy {t}"),
            Submit(t) => write!(f, "submit {t}"),
            Match(t, x, y) => write!(f, "match {t} {x} {y}"),
            Decline(t, marriage) => write!(f, "decline {} {t}", if marriage { "match" } else { "peace" }),
            Triumph(x, yes) => write!(f, "{}triumph {x}", if yes { "" } else { "refuse " }),
            Honor(x) => write!(f, "honor {x}"),
            Heir(Some(x)) => write!(f, "heir {x}"),
            Heir(None) => write!(f, "heir nobody"),
            Call => write!(f, "call"),
            BuyOff(x) => write!(f, "buy-off {x}"),
            Face(x) => write!(f, "face {x}"),
            Ignore(x) => write!(f, "ignore {x}"),
            Share(p) => write!(f, "share {}", p.name()),
            Dues(n) => write!(f, "dues {n}"),
            Tribute(n) => write!(f, "tribute {n}"),
            Pray(g) => write!(f, "pray {g}"),
            Adopt(g) => write!(f, "adopt {g}"),
            Leave(g) => write!(f, "leave {g}"),
            Give(g) => write!(f, "offer {g}"),
            House(c) => write!(f, "house {c}"),
            Slaughter(k) => write!(f, "slaughter {}", Ware::Animal(k).name()),
            Make(a) => write!(f, "make {}", a.name()),
            Buy(x, a) => write!(f, "buy {x} {}", a.name()),
            Sell(x, a) => write!(f, "sell {x} {}", a.name()),
            Gift(x, n) => write!(f, "gift {x} {n}"),
            Mend(x, y) => write!(f, "mend {x} {y}"),
            Back(x, y) => write!(f, "back {x} {y}"),
            Learn(x, t) => write!(f, "learn {x} {}", t.name()),
            Hone(k) => write!(f, "hone {}", skills::NAMES.get(k).unwrap_or(&"unknown")),
            QuitGang => write!(f, "quit gang"),
            QuitWarband => write!(f, "quit warband"),
            Children(yes) => write!(f, "children {}", if yes { "yes" } else { "no" }),
            Work(w) => write!(f, "work {}", match w { Work::Hard => "hard", Work::Usual => "usual", Work::Little => "little" }),
            Raid(t) => write!(f, "raid {t}"),
            Seize(t) => write!(f, "seize {t}"),
            Conquer(t) => write!(f, "conquer {t}"),
            Demand(t) => write!(f, "demand {t}"),
            Join(t) => write!(f, "join {t}"),
            Visit(c) => write!(f, "visit {c}"), Return => f.write_str("return"),
            Move(c) => write!(f, "move {c}"),
            other => {
                let key = match other {
                    Priest => "priest", Resign => "resign", Build => "build", Clear => "clear", Sow => "sow", Tame => "tame",
                    Guild => "guild", Depart => "depart", Drink => "drink", Play => "play",
                    Tend(_) => "tend", Talk(_) => "talk", Court(_) => "court", Wed(_) => "wed", Refuse(_) => "refuse", Beg(_) => "beg", Part(_) => "part",
                    Challenge(_) => "challenge", Strike => "strike", Heavy => "heavy", Guard => "guard",
                    Yield => "yield", Spare => "spare", Kill => "kill",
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

type Choices = BTreeMap<Option<SimId>, Vec<(Deed, Result<Offer, String>)>>;

#[derive(Debug, Default)]
pub struct Living {
    bout: Option<bout::Bout>,
    away: Option<usize>,
    who: SimId,
    since: u32,
    spent: u8,
    work: Work,
    children: bool,
    regard: BTreeMap<SimId, f32>,
    suitors: BTreeSet<SimId>,
    moments: Vec<moments::Moment>,
    raised: BTreeMap<(moments::Kind, SimId), u32>,
    betrayed: Option<(SimId, SimId)>,
    sided: BTreeSet<(SimId, SimId)>,
    before: Vec<SimId>,
    said: Option<String>,
    pub calls: bool,
    proposed: bool,
    tidings: Vec<(u32, i8, String)>,
    last: Memory,
    spent_food: BTreeMap<&'static str, f32>,
    aims: [bool; 13],
    // These need an active tribe. Weigh them between months, never while drawing the page.
    gods: BTreeSet<u32>,
    choices: Choices,
    ideas: Vec<(Tech, f64)>,
    strength: f32,
    ran: bool,
    withhold: bool,
    refuse_march: Option<SimId>,
    ballot: Ballot,
    election: Option<Result<f64, &'static str>>,
    sailed: Option<u32>,
    muster: Option<u32>,
    gave: Option<u32>,
    bargain: Option<(u32, Deed)>,
    pub(crate) hire: Option<u32>,
    pub(crate) persecute: Option<u32>,
    pub(crate) recruit: Option<u32>,
    orders: rule::Orders,
    abroad: abroad::Talks,
    pub(crate) cases: crime::hearing::Cases,
    seat: Option<politics::SeatOdds>,
    tended: BTreeSet<SimId>,
    risks: BTreeMap<SimId, (f64, String, String)>,
}

#[derive(Debug, Default)]
struct Memory {
    month: u32,
    followers: BTreeSet<SimId>,
    keeper: SimId,
    grain: SimId,
    food: f32,
    tribe: u32,
    chief: Option<SimId>,
    family: BTreeSet<SimId>,
    mates: BTreeSet<SimId>,
    grudges: BTreeSet<SimId>,
    ill: bool,
    hungry: bool,
    grown: bool,
    skills: [u8; skills::COUNT],
    knows: tech::Knowledge,
    mark: usize,
    dead: bool,
}

#[cfg(test)]
pub(crate) fn offered(w: &World, d: Deed) -> Option<f64> {
    let before = w.fingerprint();
    let c = format!("m{} do {d}", w.month);
    let read = crate::god::read(&c).unwrap()[0];
    assert_eq!(read.act, Act::Do(d));
    assert_eq!(crate::god::read(&read.to_string()).unwrap()[0], read);
    assert!(shown(w).contains(&format!(r#""act":"do {d}""#)));
    let odds = check(w, d).unwrap().odds;
    assert_eq!(w.fingerprint(), before);
    odds
}

/// In tests with the first tribe already taken up for its month.
#[cfg(test)]
pub(crate) fn play_here(w: &mut World, id: SimId) {
    w.activate(0);
    act(w, Act::Live(Some(id))).unwrap();
    w.activate(0);
}

pub(crate) fn is(world: &World, id: SimId) -> bool {
    world.living.as_ref().is_some_and(|l| l.who == id && world.sim(id).alive)
}

#[derive(Debug, Default)]
pub(crate) struct Ballot {
    pub stand: bool,
    pub war: Option<bool>,
}

fn sworn_leader(w: &World, id: SimId) -> Option<SimId> {
    let s = w.sim(id);
    if !s.alive || s.is_bound(w.month) { return None; }
    let captain = warbands::of(w, id).map(|b| w.warbands[b].captain);
    captain.filter(|&c| c != id && w.sim(c).alive && w.sim(c).tribe == s.tribe).or_else(|| {
        w.tribe_around(id).chief.filter(|&c| c != id && w.sim(c).alive && crate::oaths::bound_to(w, id, c))
    })
}

/// The call has gone out and the party is leaving. An omen or a payment that
/// kept everyone at home costs nobody their good name.
pub(crate) fn fall_out(w: &mut World, t: usize, party: &mut Vec<SimId>) -> Option<SimId> {
    let l = w.living.as_ref()?;
    let id = l.who;
    let leader = l.refuse_march?;
    if !party.contains(&id) || sworn_leader(w, id) != Some(leader) { return None; }
    party.retain(|&m| m != id);
    w.activate(t);
    if warbands::comrades(w, id, leader) { warbands::leave(w, id); }
    if !crate::oaths::breaks(w, id) { crate::reputation::forsworn(w, id, crate::oaths::BROKEN); }
    w.activate(t);
    let l = w.living.as_mut().unwrap();
    l.refuse_march = None;
    l.tidings.push((w.month, -1, format!("You stayed behind and broke your word to {}", person(leader))));
    Some(id)
}

pub(crate) fn withholds(w: &mut World, id: SimId) -> bool {
    w.living.as_mut().is_some_and(|l| l.who == id && std::mem::take(&mut l.withhold))
}

pub(crate) fn ballot(w: &mut World) -> Option<(SimId, Ballot)> {
    let l = w.living.as_mut()?;
    w.tribe.members.contains(&l.who).then(|| (l.who, std::mem::take(&mut l.ballot)))
}

pub(crate) fn nursing(world: &World, patient: SimId) -> Option<SimId> {
    let l = world.living.as_ref()?;
    (l.tended.contains(&patient) && world.sim(l.who).alive && camp::within_reach(world, l.who, patient)).then_some(l.who)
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

#[derive(Clone, Debug, Default)]
struct Offer {
    price: f32,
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

fn gods(w: &World, l: &Living, s: &Sim) -> String {
    if !s.alive { return "[]".into(); }
    list(&l.gods, |&g| {
        let says = roles::office(w, g).map_or_else(|| format!("This faith {}", belief::rule(w, g)), |o| {
            let also = o.second.map_or(String::new(), |r| format!(", and {}", r.name()));
            format!("{} of {}{also}", if o.she { "Goddess" } else { "God" }, o.main.name())
        });
        let deeds = l.choices.get(&None).into_iter().flatten().map(|x| x.0).filter(|&d| match d {
            Pray(k) | Adopt(k) | Leave(k) | Give(k) => k == g,
            Priest | Resign => g == s.faith,
            _ => false,
        });
        format!(r#"{{"id":{g},"name":{},"says":{},"share":{:.0},"deeds":{}}}"#,
            text(&petitioner::god_named(w, g)), text(&says), 100.0 * pantheon::share(s, g), offers(w, deeds))
    })
}

fn craft_guild(w: &World, s: &Sim) -> Option<usize> {
    w.guilds.iter().position(|g| g.kind == guilds::GuildKind::Craft && g.ended.is_none() && g.tribe == w.tribe.id && g.cell == s.camp)
}

// These questions need the tribe's land, rolls, prices or gods. Ask once with the
// tribe in hand. The page and the command both get the answer through check.
fn choices(w: &World, l: &mut Living) {
    l.choices.clear();
    l.risks.clear();
    let id = l.who;
    let s = w.sim(id);
    if !s.is_adult() { return; }
    let mut show = |d: Deed| {
        let answer = village_offer(w, s, d);
        l.choices.entry(d.other()).or_default().push((d, answer));
    };
    if w.cfg.bondage { show(SellSelf); }
    if crate::temple_politics::on(w) && w.tribe.chief == Some(id) {
        for d in TEMPLE { show(d); }
    }
    for &g in &l.gods {
        if pantheon::share(s, g) > 0.0 {
            show(Pray(g));
            show(Give(g));
            if pantheon::gods(s).count() > 1 { show(Leave(g)); }
        } else {
            if pantheon::may_ask(w, s, g) { show(Pray(g)); }
            show(Adopt(g));
        }
    }
    if vice::of_age(s) && specialists::is_priest(s) { show(Resign); }
    else if vice::of_age(s) && w.cfg.specialists && belief::wants_priests(&w.tribe) && (specialists::priesthood(w, id).is_some() || w.tribe.members.iter().any(|&x| specialists::is_priest(w.sim(x)))) { show(Priest); }
    let hosts = l.away.and_then(|c| visit::host(w, c)).map(|i| &w.tribes[i]);
    let folk = hosts.unwrap_or(&w.tribe);
    let near = |b: &Sim| l.away.map_or_else(|| camp::within_reach(w, id, b.id), |c| b.camp == c);
    for &x in &folk.members {
        let b = w.sim(x);
        if x == id || !b.alive || !b.is_adult() || !near(b) || !w.cfg.crime { continue; }
        if folk.id != w.tribe.id { continue; }
        let theft = crime::pickings(w, id, x).map_or("", |(d, _, _)| crime::warning(w, id, x, d));
        let beating = crime::warning(w, id, x, crime::Deed::Beating);
        let killing = crime::warning(w, id, x, crime::Deed::Killing);
        let fight = if beating == killing { format!("If found guilty, expect {beating}.") }
            else { format!("If found guilty, expect {beating} for beating them, {killing} for killing them.") };
        l.risks.insert(x, (duel(w, s, b), theft.into(), fight));
    }
    if s.camp == camp::NO_CAMP { return; }
    if homes::on(w) {
        if homes::site(w, id).is_some() { show(Build); }
        let head = s.partner.filter(|_| s.is_female()).unwrap_or(id);
        let cells: BTreeSet<_> = w.sim(head).homes.iter().filter(|h| h.stands()).map(|h| h.cell as usize).collect();
        for c in cells {
            if c != s.camp && w.tribe.cells.contains(&c) { show(House(c)); }
        }
    }
    if let Some(house) = farm::household(w, id) {
        if w.cfg.farming && farm::knows_how(w, &house) {
            show(Clear);
            if !s.fields.is_empty() { show(Sow); }
        }
        if w.cfg.husbandry {
            if herds::can_tame(w, &house).is_some() { show(Tame); }
            for (k, &n) in s.herd.iter().enumerate() {
                if n >= 1.0 { show(Slaughter(k)); }
            }
        }
    }
    for a in Artifact::ALL {
        if tech::can_make(w, id, a) || a.is_heavy() && rest::own_project(w, id, a) { show(Make(a)); }
    }
    if guilds::on(w) {
        if guilds::of(w, id).is_some_and(|i| w.guilds[i].kind == guilds::GuildKind::Craft) { show(Depart); }
        else if craft_guild(w, s).is_some() && s.guild.is_none() { show(Guild); }
    }
    if vice::of_age(s) && vice::house_at(w, s.camp, vice::Trade::Tavern).is_some() {
        if crate::brewing::on(w) { show(Drink); }
        if w.cfg.gambling && w.cfg.crime { show(Play); }
    }
    if !trade::on(w) || w.tribe.outcast.is_some() || crate::sieges::shut(w, s.camp) { return; }
    for &x in &folk.members {
        let b = w.sim(x);
        if x == id || !b.alive || !b.is_adult() || b.is_bound(w.month) || b.camp == camp::NO_CAMP || !near(b) || crate::sieges::shut(w, b.camp) || household::owner(w, x) == household::owner(w, id) { continue; }
        if guilds::on(w) && (guilds::reckons_in_coin(w, x) || guilds::reckons_in_coin(w, id)) {
            if s.coin > 0.0 && b.store + b.grain >= 2.0 { show(Buy(x, Ware::Food)); }
            if b.coin > 0.0 && s.store + s.grain >= 1.0 { show(Sell(x, Ware::Food)); }
        }
        for a in Artifact::ALL {
            if b.goods[a as usize] > 1 && tech::can_use(s.knows, a) && s.goods[a as usize] < u8::MAX { show(Buy(x, Ware::Goods(a))); }
            if s.goods[a as usize] > 0 && tech::can_use(b.knows, a) && tech::lacks(w, &b.goods, a) { show(Sell(x, Ware::Goods(a))); }
        }
        if w.cfg.husbandry && tech::knows(s.knows, Tech::Husbandry) {
            for (k, &n) in b.herd.iter().enumerate() {
                if n > 0.0 && crate::nomads::spare(w, x, k) >= 1.0 && crate::nomads::would_keep(w, id, k) { show(Buy(x, Ware::Animal(k))); }
            }
        }
    }
}

fn village_offer(w: &World, s: &Sim, d: Deed) -> Result<Offer, String> {
    let id = s.id;
    let mut o = Offer::default();
    match d {
        SellSelf => o.says = crate::bondage::terms(w, id)?,
        TempleGift | Blessing | Tax | Exempt | Plunder | Penance => o.says = crate::temple_politics::terms(w, id, d)?,
        Pray(_) => {
            require(s.vow.is_none(), "you still await an answer")?;
            o.says = if pantheon::may_ask(w, s, s.faith) { "You will wait to see whether help comes." }
                else if pantheon::gods(s).count() > 1 { "Give more of your devotion to this god." }
                else { "You keep to this god alone." }.into();
        }
        Give(_) => {
            let food = pantheon::offering(w, id);
            require(food > 0.0, "you have no food to spare")?;
            o.says = format!("{food:.2} months of food.");
        }
        Adopt(g) => {
            let chance = pantheon::willing(w, s, g);
            require(chance > 0.0, "you are sworn to another god")?;
            if chance < 1.0 {
                o.says = "You would have to give up your other gods.".into();
                o.odds = Some(chance);
            }
        }
        Leave(g) => require(!specialists::is_priest(s) || s.faith != g, "leave the priesthood first")?,
        Priest => {
            require(belief::called(s), "you lack the calling")?;
            o.odds = Some(specialists::priesthood(w, id).ok_or("nobody here can keep you as a priest")?.1);
        }
        Build => {
            let (_, h) = homes::site(w, id).unwrap();
            o.says = format!("{:.0}% built, {:.0}% sound.", h.done * 100.0, h.state * 100.0);
        }
        Clear => require(farm::best_open(w, id).is_some(), "there is no ground left to clear")?,
        Sow => {
            require(matches!(farm::local_month(w), farm::SOWING | 0), "it is not the month for sowing")?;
            require(s.fields.iter().all(|f| f.sown.is_none()), "the crop is in the ground")?;
            require(farm::seed_at_hand(w, &farm::household(w, id).unwrap()) >= 1.0, "you have too little seed")?;
        }
        Tame => o.odds = herds::can_tame(w, &farm::household(w, id).unwrap()),
        Make(a) if a.is_heavy() => {
            require(s.starvation < rest::TRAIN_RESERVE, "you are too hungry to keep at the work")?;
            require(s.goods[a as usize] < u8::MAX, "you have no room for more")?;
            let cost = a.work_cost(w);
            let done = s.project.map_or(0.0, |p| p.progress);
            o.says = format!("For yourself. {:.0}% done. A month of work costs {:.2} months of food. Keep at it until it is finished.", 100.0 * done / cost, a.food_cost(w) / cost);
        }
        Make(a) => {
            require(s.starvation <= tech::TINKER_RESERVE, "you are too hungry to work at a craft")?;
            require(s.goods[a as usize] < u8::MAX, "you have no room for more")?;
            o.odds = Some(tech::making(w, id));
        }
        Buy(x, item) | Sell(x, item) => {
            let (buyer, seller) = if matches!(d, Buy(..)) { (id, x) } else { (x, id) };
            let cell = w.sim(seller).camp;
            let prices = trade::going(w, cell);
            if item == Ware::Food {
                o.price = prices.grain;
                require(crate::banking::value(w, buyer, seller) >= o.price, "too little coin")?;
                if worth::on(w) {
                    require(seller == id || worth::house(w, seller).sells(o.price) >= 1.0, "they need their food")?;
                    require(buyer == id || worth::house(w, buyer).buys(o.price) >= 1.0, "they have food enough")?;
                }
                o.says = format!("A month’s food for {:.2} coin.", o.price);
            } else {
                let ware = match item { Ware::Goods(a) => market::thing(a), Ware::Animal(k) => market::beasts(k), _ => unreachable!() };
                let rate = market::rate(w, cell, ware);
                require(seller == id || market::would_sell(w, seller, ware, rate), "they will not sell at this price")?;
                require(buyer == id || market::would_buy(w, buyer, crime::wealth(w, buyer), rate), "they will not pay that much")?;
                o.price = market::usual(w, ware) * rate * prices.goods;
                require(o.price > 0.0 && worth::can_pay(w, buyer, seller, o.price), "there is no way to pay for it")?;
                o.says = format!("One for the worth of {:.2} months of food.", o.price);
            }
        }
        Guild => {
            require(guilds::is_craftsman(w, id) && guilds::free_to_join_kind(w, guilds::GuildKind::Craft, id), "they want a skilled free hand")?;
            require(w.guilds[craft_guild(w, s).unwrap()].members.len() < guilds::MAX_GUILD, "the guild is full")?;
            o.odds = Some(guilds::TAKE_IN);
        }
        Drink => {
            let h = vice::house_at(w, s.camp, vice::Trade::Tavern).unwrap();
            let cost = taverns::price(w, h, id).ok_or("there is no beer you can buy")?;
            o.says = format!("The worth of {cost:.2} months of food.");
        }
        Play => require(vice::player(w, id).is_some(), "it takes two with something to stake")?,
        House(_) | Resign | Depart | Slaughter(_) => (),
        _ => unreachable!(),
    }
    Ok(o)
}

fn village_deed(w: &mut World, id: SimId, d: Deed, o: Offer) -> Result<String, String> {
    let yes = |w: &mut World| w.living_rng.gen_bool(o.odds.unwrap());
    Ok(match d {
        Pray(g) => {
            pantheon::petition(w, id, g);
            format!("You prayed to {}", petitioner::god_named(w, g))
        }
        Adopt(g) => {
            pantheon::turn(w, id, g, pantheon::Cause::Neighbours);
            if pantheon::share(w.sim(id), g) > 0.0 { format!("You took up the worship of {}", petitioner::god_named(w, g)) }
            else { "You kept to your old faith".into() }
        }
        Leave(g) => {
            pantheon::renounce(w, id, g);
            format!("You gave up the worship of {}", petitioner::god_named(w, g))
        }
        Give(g) => {
            pantheon::offer(w, id, g);
            format!("You gave food to {}", petitioner::god_named(w, g))
        }
        Priest if yes(w) => {
            let (e, _) = specialists::priesthood(w, id).unwrap();
            specialists::take_on(w, e, id, specialists::Role::Priest);
            format!("{} took you on as a priest", person(e))
        }
        Priest => "You found nobody willing to keep you as a priest".into(),
        Resign => {
            specialists::release(w, id);
            "You left the priesthood".into()
        }
        Build => {
            let progress = homes::raise(w, id, d.days() as f32 / 30.0);
            format!("Your work on the house is {:.0}% done", progress * 100.0)
        }
        Clear | Sow => {
            let camp = w.tribe.camp;
            w.tribe.camp = w.sim(id).camp;
            let said = if d == Clear {
                farm::clear(w, id, 1);
                "You cleared a plot"
            } else if farm::sow(w, &farm::household(w, id).unwrap()) {
                farm::first_sowing(w, id);
                "You sowed your fields"
            } else { "You could not get the seed in" };
            w.tribe.camp = camp;
            said.into()
        }
        Tame if yes(w) => {
            herds::catch(w, &farm::household(w, id).unwrap());
            "You brought home a herd".into()
        }
        Tame => "You came home empty-handed".into(),
        Slaughter(k) => {
            let meat = herds::drive_off(w, id, k, 1.0, None);
            w.stats.slaughtered[k] += 1.0;
            w.stats.meat[k] += meat as f64;
            household::put(w, id, meat);
            format!("You put by {meat:.1} months of meat")
        }
        Make(a) if a.is_heavy() => rest::make(w, id, a, d.days() as f32 / 30.0),
        Make(a) if yes(w) => {
            tech::build(w, id, id, a);
            format!("You made {}", a.name())
        }
        Make(_) => "The work came to nothing".into(),
        Buy(x, item) | Sell(x, item) => {
            let (buyer, seller) = if matches!(d, Buy(..)) { (id, x) } else { (x, id) };
            let amount = if item == Ware::Food {
                let paid = money::in_coin_only(w, |w| guilds::settle(w, buyer, seller, o.price));
                if paid <= 0.0 { return Ok("They could not agree on the coin".into()); }
                let food = crime::pay_food(w, seller, seller, buyer, (paid / o.price).min(1.0));
                format!("{food:.2} months of food")
            } else {
                if worth::pay(w, buyer, seller, o.price).is_none() { return Ok("They could not agree on payment".into()); }
                match item {
                    Ware::Goods(a) => {
                        w.sim_mut(seller).goods[a as usize] -= 1;
                        crate::tools::sold(w, a);
                        trade::received(w, buyer, a);
                    }
                    Ware::Animal(k) => { herds::drive_off(w, seller, k, 1.0, Some(buyer)); }
                    _ => unreachable!(),
                }
                item.name().into()
            };
            if buyer == id { format!("You bought {amount} from {}", person(x)) } else { format!("You sold {amount} to {}", person(x)) }
        }
        Guild if yes(w) => {
            let g = craft_guild(w, w.sim(id)).unwrap();
            guilds::join(w, g, id);
            "The craft guild took you in".into()
        }
        Guild => "The guild turned you away".into(),
        Depart => {
            guilds::leave(w, id);
            "You left the craft guild".into()
        }
        Drink => {
            let h = vice::house_at(w, w.sim(id).camp, vice::Trade::Tavern).unwrap();
            taverns::drink(w, h, id);
            "You drank at the tavern".into()
        }
        Play => {
            let x = vice::player(w, id).unwrap();
            let house = vice::house_at(w, w.sim(id).camp, vice::Trade::Gaming);
            vice::game(w, &adults(w), [id, x], house);
            format!("You played for stakes with {}", person(x))
        }
        _ => unreachable!(),
    })
}

fn gift_store(w: &World, id: SimId) -> SimId {
    let s = w.sim(id);
    if s.is_adult() && !s.is_bound(w.month) { household::owner(w, id) } else { id }
}

fn resting(s: &Sim) -> &'static str {
    use life::Rest::*;
    match s.resting {
        Some(Expecting) => "late in pregnancy",
        Some(Nursing) => "nursing a newborn",
        Some(Ill) => "resting after falling ill",
        Some(Hostage) => "held hostage",
        Some(Levy) => "away with the levy",
        Some(Corvee) => "called away to work for the ruler",
        Some(Prayer) => "living a life of prayer",
        None => "sitting out this month",
    }
}

fn bound(s: &Sim) -> &'static str {
    use crate::bondage::Kind::*;
    match s.bond.map(|b| b.kind) {
        Some(Slave) => "enslaved",
        Some(Debt) => "working off a debt",
        Some(Penal) => "working off a theft",
        None => "held captive",
    }
}

fn check(w: &World, deed: Deed) -> Result<Offer, String> {
    let l = w.living.as_ref().ok_or("whose life are you living?")?;
    let id = l.who;
    let a = w.sim(id);
    require(a.alive, "your life is over")?;
    if let Some(b) = l.bout.as_ref().filter(|b| b.done.is_none()) { return b.offer(deed); }
    require(!bout::is_move(deed), "you are not fighting")?;
    let t = home(w, id).ok_or("you have no people here")?;
    let tribe = &w.tribes[t];
    let chief = tribe.chief == Some(id);
    require(a.is_adult() || deed.young(), "you are still a child")?;
    if deed == Return {
        require(l.away.is_some(), "you are already home")?;
        return Ok(Offer { says: "The walk home was counted on the way out.".into(), ..Offer::default() });
    }
    if l.away.is_some() && deed.other().is_none() { return Err("go home first".into()); }
    let days = visit::days(w, deed);
    require(days <= DAYS - l.spent, "too few days left this month")?;
    if days > 0 {
        if a.sits_out && !matches!(deed, Pray(_)) { return Err(format!("you are {}", resting(a))); }
        if a.is_bound(w.month) && !deed.young() { return Err(format!("you are {}", bound(a))); }
    }
    let mut offer = Offer::default();
    if let Some(x) = deed.other() {
        if let Some(c) = l.away {
            require(x != id && (x as usize) < w.sims.len() && w.sim(x).camp == c && visit::host(w, c).is_some_and(|b| w.tribes[b].members.contains(&x)), "they are not in this camp")?;
            if !tribe.members.contains(&x) {
                require(matches!(deed, Talk(_) | Gift(..) | Buy(..) | Sell(..) | Fight(_) | Challenge(_)), "you cannot do that among another people")?;
            }
        } else { require(x != id && tribe.members.contains(&x), "choose another of your people")?; }
        let b = w.sim(x);
        require(b.alive && b.is_born(), "they are not here")?;
        require(matches!(deed, Tend(_)) || deed.young() || b.is_adult(), "they are still a child")?;
        require(l.away.is_some() || days == 0 || camp::within_reach(w, id, x), "they live too far away")?;
    }
    let r = |x| regard(w, l, x) as f64;
    match deed {
        Visit(c) => return visit::offer(w, t, a, c),
        Escape => {
            require(!l.ran, "you have already tried to escape this month")?;
            let (odds, risk) = if crate::kidnap::held(w, id) {
                (crate::kidnap::odds(w, id), "If you fail they will still hold you for ransom.".into())
            } else { crate::bondage::escape(w, t, id)? };
            offer.odds = Some(odds);
            offer.says = risk;
        }
        SellSelf if !w.cfg.bondage => return Err("bondage is turned off".into()),
        RaiseArmy | Disband => {
            require(crate::armies::on(w), "standing armies are turned off")?;
            require(chief, "only the ruler commands the army")?;
            if deed == RaiseArmy {
                require(l.muster != Some(w.month), "you have already called for soldiers this month")?;
                crate::armies::ready(w, t)?;
                offer.says = "Keep a year’s pay in hand for six. Pay at least 1.15 food a month each, more for officers. More may join as you grow richer. Unpaid, they may take your seat.".into();
            } else {
                crate::armies::paid(w, t)?;
                offer.says = "Their pay stops. More farmers may have to march in their stead.".into();
            }
        }
        CancelHire => {
            require(crate::mercenaries::on(w), "mercenaries are turned off")?;
            require(chief, "only the ruler can call off a band")?;
            require(l.hire == Some(tribe.id), "you have not sent for a band")?;
            offer.says = "No pay changes hands until you march.".into();
        }
        Hire | Company => {
            require(chief, "only the ruler can send for soldiers")?;
            if deed == Hire {
                require(crate::mercenaries::on(w), "mercenaries are turned off")?;
                require(l.hire.is_none(), "you have already sent word")?;
                let price = crate::mercenaries::quote(w, t, id)?;
                offer.says = format!("At today’s strength the band asks {price:.2} food. You need twice the fee. Those still free when you march may take the pay and stay home.");
            } else {
                require(crate::companies::on(w), "companies are turned off")?;
                offer.says = crate::companies::terms(w, t, id)?;
            }
        }
        Cap | Lift => {
            require(crate::pricefix::on(w), "price caps are turned off")?;
            require(chief, "only the ruler can fix prices")?;
            if deed == Cap {
                crate::pricefix::dearth(w, t)?;
                offer.says = "Cut the price by 8 to 50 percent for at least several months. Merchants may hold grain back. If the hungry go without, you lose standing.".into();
            } else {
                crate::pricefix::term(w, t, id)?;
                offer.says = "Sellers may ask what they like again, even in a dearth.".into();
            }
        }
        Persecute | Tolerate => {
            require(w.cfg.belief, "faith is turned off")?;
            require(chief, "only the ruler can give that order")?;
            if deed == Persecute {
                require(l.persecute.is_none(), "you already persecute other faiths")?;
                belief::can_persecute(w, tribe, a)?;
                offer.says = "At no cost to you, people may be forced to turn, fined, beaten or driven out. Those who hold fast will bear a grudge.".into();
            } else {
                require(l.persecute == Some(tribe.id), "you have ordered no persecution")?;
                offer.says = "Leave them to their gods. Old grievances remain.".into();
            }
        }
        TempleGift | Blessing | Tax | Exempt | Plunder | Penance => {
            require(crate::temple_politics::on(w), "temple politics are turned off")?;
            require(chief, "only the ruler can give that order")?;
            require(deed != TempleGift || l.gave != Some(w.month), "you have already given this month")?;
            // A ruler who restores the exemption may ask for a blessing in the same month.
            if matches!(deed, Tax | Exempt | Plunder | Blessing)
                && let Some((when, last)) = l.bargain && when == w.month {
                require((last, deed) == (Exempt, Blessing), "you have already dealt with the priests this month")?;
            }
            return l.choices.get(&None).and_then(|v| v.iter().find(|x| x.0 == deed))
                .ok_or("there is no call for that here")?.1.clone();
        }
        RefuseMarch | March => {
            require(sworn_leader(w, id).is_some(), "you are sworn to neither captain nor ruler")?;
            if deed == RefuseMarch {
                require(l.refuse_march.is_none(), "you have already refused the march")?;
                offer.says = "If called to march, you will stay home, leave your band and break your oath to the ruler. Your good name will suffer.".into();
            } else {
                require(l.refuse_march.is_some(), "you have not refused the march")?;
            }
        }
        Withhold | Swear => {
            require(crate::oaths::on(w), "nobody swears here")?;
            require(!a.is_bound(w.month), "only a free person can swear")?;
            if deed == Withhold {
                require(!l.withhold, "you have already decided to refuse")?;
                offer.says = "When the next ruler asks, you will hold back your word. An oath already sworn still holds.".into();
            } else {
                let ruler = tribe.chief.filter(|&c| w.sim(c).alive).ok_or("you have no ruler")?;
                require(!chief, "you cannot swear to yourself")?;
                require(!crate::oaths::bound_to(w, id, ruler), "you have already sworn to this ruler")?;
                offer.says = format!("Going against {} afterwards will cost you your good name.", w.sim(ruler).name);
            }
        }
        Stand | Vote(_) => {
            require(crate::citizens::on(w), "there are no assemblies here")?;
            let odds = l.election.ok_or("you are not a citizen")??;
            if let Vote(yes) = deed {
                offer.on = l.ballot.war == Some(yes);
                offer.says = "Your answer counts for one citizen. You can change it before the assembly meets.".into();
            } else {
                require(!l.ballot.stand, "you are already standing")?;
                offer.odds = Some(odds);
                offer.says = "Your chances if the citizens chose today. You must still be a citizen when they meet.".into();
            }
        }
        Sail | BreakAway => {
            require(crate::colonies::on(w), "colonies are turned off")?;
            require(chief, "only the ruler can give that order")?;
            if deed == Sail {
                require(l.sailed != Some(w.month), "you have already asked this year")?;
                let (_, _, _, odds) = crate::colonies::voyage(w, t)?;
                require(l.orders.party, "too few households can go or stay behind")?;
                offer.odds = Some(odds);
                offer.says = "If they agree, the most ambitious head leads them to the best open shore.".into();
            } else {
                let bond = w.colonies.bonds.get(&tribe.id).ok_or("you owe no mother people a bond")?;
                offer.says = format!("You and the {} will no longer come to one another’s defence as kin.", people(bond.mother));
            }
        }
        Triumph(..) | Honor(_) | Heir(_) | Call | Share(_) | Dues(_) | Tribute(_) | BuyOff(_) | Face(_) | Ignore(_) => return rule::offer(w, l, deed),
        Talk(_) => offer.says = "You may grow closer.".into(),
        Gift(x, n) => {
            let from = gift_store(w, id);
            if !a.is_adult() || a.is_bound(w.month) {
                require(a.store >= n as f32, "you have too little food of your own to give")?;
            }
            require(household::owner(w, id) != household::owner(w, x), "you already share a store")?;
            require(n > 0 && w.sim(from).store >= n as f32, "you have too little food in store")?;
        }
        Beg(x) => {
            offer.odds = Some(moments::begging(w, id, x, r(x))?);
            offer.says = "A month’s food, if they give it. Asking wears on them a little.".into();
        }
        Mend(x, y) | Back(x, y) => {
            require(x != y && y != id && tribe.members.contains(&y) && w.sim(y).alive && bears(w.sim(x), y), "there is no quarrel between them")?;
            if let Mend(..) = deed {
                offer.odds = Some((0.6 * r(x) + 0.003 * w.sim(x).t(Trait::Generosity) as f64).min(1.0));
                offer.says = format!("If it works, {} will think better of you.", w.sim(y).name);
            } else {
                require(!l.sided.contains(&(x, y)), "you have already taken their side")?;
                offer.says = format!("They will think better of you, and {} worse.", w.sim(y).name);
            }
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
        Tend(x) => {
            let b = w.sim(x);
            require(b.ill_until > w.month, "they are well again")?;
            require(!l.tended.contains(&x), "you have already tended them this month")?;
            offer.odds = Some((0.5 * skills::effect(a, skills::HEALING) as f64).min(1.0));
            offer.says = "A chance to shorten their illness by a month.".into();
            if b.sick.is_some() { offer.says.push_str(" You may catch it too."); }
        }
        Steal(x) => {
            require(w.cfg.crime, "there is no theft here")?;
            let (_, n, seen) = crime::pickings(w, id, x).ok_or("nothing there worth stealing")?;
            let (_, penalty, _) = l.risks.get(&x).ok_or("they are out of reach")?;
            offer.says = format!("Up to {n:.1} months of food, less if hidden. A {:.0}% chance of being seen. If found guilty, expect {penalty}.", seen * 100.0);
        }
        Fight(x) | Challenge(x) => {
            require(w.cfg.crime && !w.sim(x).sits_out, "they cannot fight you now")?;
            let (odds, _, penalty) = l.risks.get(&x).ok_or("they are out of reach")?;
            offer.odds = Some(*odds);
            offer.says = format!("Either of you may die. {penalty}");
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
            require(crews::of(w, x).is_none(), "they already belong to a gang")?;
            require(warbands::of(w, x).is_none(), "they already belong to a warband")?;
            if w.sim(x).is_bound(w.month) { return Err(format!("they are {}", bound(w.sim(x)))); }
            if w.sim(x).sits_out { return Err(format!("they are {}", resting(w.sim(x)))); }
            require(tribe.chief != Some(x), "they lead your people")?;
            require(crews::of(w, id).is_none_or(|c| w.crews[c].members.len() < bosses::GANG), "the gang is full")?;
            offer.odds = Some(((crews::readiness(w, x) + crews::trust(w, x, id)) as f64 * r(x)).clamp(0.0, 1.0));
        }
        Rob(x) | Press(x) => {
            require(bosses::gang_of(w, id).is_some() && bosses::can_order(w, id), "you have no gang to send")?;
            require(!crews::mates(w, id, x) && household::anytime(w, id) != household::anytime(w, x), "they are one of your own")?;
            require(bosses::paid_by(w, x).is_none(), "they pay for protection already")?;
            offer.says = "If they resist, they or your people may be hurt or killed.".into();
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
            require(!chief, "you already lead your people")?;
            let seat = l.seat.as_ref().ok_or("you have no claim to the seat")?;
            let chance = seat.chance;
            offer.odds = Some(chance);
            if let Some(c) = tribe.chief {
                require(camp::same(w, id, c) || w.land.season_of(&tribe.cells, w.month) > camp::FAT_SEASON, "wait until the camps gather")?;
                let title = crate::statecraft::title(w, tribe.state.regime, c);
                if let Some([ours, theirs]) = &seat.sides {
                    let side = |backing: &politics::Backing| {
                        let (n, strength, ids) = backing.likely();
                        let names = ids.iter().map(|&x| w.sim(x).name.as_str()).collect::<Vec<_>>().join(" and ");
                        let who = if ids.is_empty() { String::new() } else { format!(", most often {names}") };
                        format!("{n:.1} allies on average (strength {strength:.1}){who}")
                    };
                    offer.says = format!("If it comes to a fight, expect {} with you and {} with the {title}. Others who follow your patron may side with you.", side(ours), side(theirs));
                } else {
                    offer.says = format!("The {title} gave way without a fight in every trial.");
                }
                offer.says.push_str(" If you lose, it may cost your life.");
                if crate::oaths::bound_to(w, id, c) { offer.says.push_str(" You swore to them: going against them breaks your oath and hurts your name."); }
                if chance == 0.0 { offer.says.push_str(" Even a victor needs a following to rule."); }
            } else {
                offer.says = format!("Your strength is {:.1}. If others resist, you may die.", seat.strength);
                require(!w.cfg.specialists || tribe.chiefdom, "your people have no use for a ruler")?;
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
            let (ours, theirs, odds) = intertribal::estimate(w, t, b, id, aim, l.strength)?;
            let band = if l.hire.is_some() { " The band may take its pay and stay home." } else { "" };
            offer.says = format!("Our strength is {ours:.1} against their {theirs:.1}, odds of {odds:.2} to one.{band} People on both sides may be killed.");
        }
        Hear(_) => {
            offer.says = if l.cases.automatic { "Custom decides all your cases." } else { "Cases you leave unanswered go by custom next month." }.into();
        }
        Guilty(n) | Acquit(n) | Repay(n) => offer.says = l.cases.offer(w, n, deed)?,
        Peace(b) | Breach(b) | Free(b) | Defy(b) | Submit(b) | Match(b, ..) | Decline(b, _) => return abroad::offer(w, l, t, b, deed),
        Demand(other) => {
            let b = w.tribe_index(other).filter(|&b| b != t).ok_or("choose another people")?;
            require(chief, "only the ruler can ask that of a people")?;
            require(intertribal::neighbours_of(w, t).contains(&b), "they live too far away")?;
            let (ours, theirs) = intertribal::sides(w, t, b, id, Aim::Conquest, l.strength);
            let theirs = theirs + crate::tribute::help(w, tribe.id, b);
            offer.odds = Some(crate::tribute::would_pay(w, t, b, ours / theirs.max(1.0))?);
            offer.says = format!("Our strength is {ours:.1} against their {theirs:.1}. They will resent it if they refuse.");
        }
        Join(other) => {
            let b = w.tribe_index(other).filter(|&b| b != t).ok_or("choose another people")?;
            require(!chief, "a ruler stays with their people")?;
            require(intertribal::neighbours_of(w, t).contains(&b), "they live too far away")?;
            require(w.tribe_population(&w.tribes[b]).any(|s| s.alive && s.is_adult() && !s.is_bound(w.month)), "nobody can take you in")?;
        }
        Move(c) => require(camps(w, t, id).contains_key(&c), "there is no other camp of yours there")?,
        Work(work) => offer.on = work == l.work,
        Children(yes) => offer.on = yes == l.children,
        _ => return l.choices.get(&deed.other()).and_then(|v| v.iter().find(|x| x.0 == deed))
            .ok_or("there is no call for that here")?.1.clone(),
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
        SellSelf => {
            crate::bondage::terms(w, id)?;
            crate::bondage::sell_oneself(w, id);
            if w.sim(id).bond.is_some() { "You gave up your freedom for food" } else { "You paid for the food and stayed free" }.into()
        }
        TempleGift | Blessing | Tax | Exempt | Plunder | Penance => {
            let answer = crate::temple_politics::order(w, id, deed)?;
            let l = w.living.as_mut().unwrap();
            match deed {
                TempleGift => l.gave = Some(w.month),
                Penance => (),
                _ => l.bargain = Some((w.month, deed)),
            }
            answer
        }
        Triumph(..) | Honor(_) | Heir(_) | Call | Share(_) | Dues(_) | Tribute(_) | BuyOff(_) | Face(_) | Ignore(_) => return rule::give(w, deed),
        Talk(x) | Court(x) => {
            let court = deed == Court(x);
            feel(w, x, if court { 0.13 } else { 0.07 });
            if court { format!("You courted {}", person(x)) } else { format!("You spent time with {}", person(x)) }
        }
        Gift(x, n) => {
            let from = gift_store(w, id);
            w.sim_mut(from).store -= n as f32;
            household::put(w, x, n as f32);
            feel(w, x, 0.1 * n as f32);
            format!("You gave {} {}", person(x), if n == 1 { "a month’s food".into() } else { format!("{n} months of food") })
        }
        Beg(x) => {
            let gives = yes(w);
            feel(w, x, -0.05);
            if !gives { return Ok(format!("{} would not give you food", person(x))); }
            let from = household::owner(w, x);
            w.sim_mut(from).store -= 1.0;
            household::put(w, id, 1.0);
            format!("{} gave you a month’s food", person(x))
        }
        Mend(x, y) => {
            if yes(w) {
                w.sim_mut(x).grudges.retain(|g| g.against != y);
                feel(w, y, 0.15);
                format!("{} let go of the grudge against {}", person(x), person(y))
            } else { format!("{} would not let go of the grudge against {}", person(x), person(y)) }
        }
        Back(x, y) => {
            w.living.as_mut().unwrap().sided.insert((x, y));
            feel(w, x, 0.15);
            feel(w, y, -0.15);
            format!("You took the side of {} against {}", person(x), person(y))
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
            // You need no telling.
            w.living.as_mut().unwrap().last.mates.remove(&x);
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
        Tend(x) => {
            let better = yes(w);
            w.living.as_mut().unwrap().tended.insert(x);
            feel(w, x, 0.1);
            skills::practise(w, id, skills::HEALING, time);
            let ill = w.sim(x).sick;
            if better {
                w.sim_mut(x).ill_until -= 1;
                if w.sim(x).ill_until <= w.month { w.sim_mut(x).sick = None; }
            }
            let mut said = if better { format!("You shortened {}’s illness by a month", person(x)) }
                else { format!("You tended {}, but they were no better", person(x)) };
            if let Some(k) = ill && crate::disease::contact(w, id, k as usize) { said.push_str(". You caught it too"); }
            said
        }
        Steal(x) => match crime::rob_alone(w, id, x) {
            None => "You found nothing to carry off".into(),
            Some((food, accused)) => {
                if accused.is_some_and(|(who, _)| who == id) { feel(w, x, -0.4); }
                let end = accused.map_or_else(String::new, |(who, _)| format!(". {} was accused", person(who)));
                format!("You stole {food:.1} months of food{end}")
            }
        }
        Challenge(x) => {
            let b = bout::Bout::new(w, id, x);
            w.living.as_mut().unwrap().bout = Some(b);
            format!("You challenged {}", person(x))
        }
        Strike | Heavy | Guard | Yield | Spare | Kill => bout::play(w, id, deed),
        Fight(x) => {
            bout::fight(w, id, x, None);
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
        _ => return village_deed(w, id, deed, offer),
    })
}

fn abroad_fight(w: &World, l: &Living, t: usize, d: Deed) -> bool {
    (bout::is_move(d) || matches!(d, Challenge(_) | Fight(_))) && l.away.is_some_and(|c| !w.tribes[t].cells.contains(&c))
}

fn do_deed(w: &mut World, deed: Deed) -> Result<String, String> {
    let offer = check(w, deed)?;
    let l = w.living.as_ref().unwrap();
    let id = l.who;
    let t = home(w, id).unwrap();
    match deed {
        Visit(c) => Ok(visit::arrive(w, t, id, c)),
        Return => {
            w.living.as_mut().unwrap().away = None;
            Ok("You walked home".into())
        }
        Escape => {
            w.living.as_mut().unwrap().ran = true;
            if crate::kidnap::held(w, id) {
                return Ok(if crate::kidnap::flee(w, id, t) { "You slipped away" } else { "They still hold you for ransom" }.into());
            }
            let caught = w.stats.bondage.escapes_caught;
            crate::bondage::run_away(w, t, id);
            Ok(if !w.sim(id).alive { "They killed you for running away" }
                else if w.stats.bondage.escapes_caught > caught { "They caught you and beat you" }
                else if w.sim(id).is_bound(w.month) { "You found no refuge" }
                else { "You got away" }.into())
        }
        RaiseArmy => {
            let raised = crate::armies::muster(w, t, id);
            let l = w.living.as_mut().unwrap();
            l.muster = Some(w.month);
            l.recruit = raised.then_some(w.tribes[t].id);
            Ok(if raised { "You took six soldiers into your pay" } else { "Too few agreed to serve in your army" }.into())
        }
        Disband => {
            crate::armies::disband(w, t);
            w.living.as_mut().unwrap().recruit = None;
            Ok("You sent your soldiers home".into())
        }
        CancelHire => {
            w.living.as_mut().unwrap().hire = None;
            Ok("You called off the band before any pay was due".into())
        }
        Hire => {
            w.living.as_mut().unwrap().hire = Some(w.tribes[t].id);
            Ok("You sent word to hire a band when you next march".into())
        }
        Company => crate::companies::order(w, t, id),
        Cap => {
            let ms = crate::pricefix::dearth(w, t)?;
            let ceiling = crate::pricefix::decree(w, t, id, &ms);
            Ok(format!("You set the price of grain at no more than {ceiling}"))
        }
        Lift => {
            crate::pricefix::lift(w, w.tribes[t].id, id, "");
            Ok("You lifted the price cap on grain".into())
        }
        Persecute | Tolerate => {
            w.living.as_mut().unwrap().persecute = (deed == Persecute).then_some(w.tribes[t].id);
            Ok(if deed == Persecute { "You ordered those of other faiths to give them up" } else { "You called off the persecution" }.into())
        }
        RefuseMarch | March => {
            w.living.as_mut().unwrap().refuse_march = sworn_leader(w, id).filter(|_| deed == RefuseMarch);
            Ok(if deed == RefuseMarch { "You will stay behind when called to march" } else { "You will march if called" }.into())
        }
        Withhold => {
            w.living.as_mut().unwrap().withhold = true;
            Ok("You will refuse the oath when next asked".into())
        }
        Swear => {
            let ruler = w.tribes[t].chief.unwrap();
            crate::oaths::swear(w, id, ruler);
            Ok(format!("You swore to {}", person(ruler)))
        }
        Stand => {
            w.living.as_mut().unwrap().ballot.stand = true;
            Ok("You put yourself forward for magistrate".into())
        }
        Vote(yes) => {
            w.living.as_mut().unwrap().ballot.war = Some(yes);
            Ok(format!("You will vote {} war at the next assembly", if yes { "for" } else { "against" }))
        }
        Sail => {
            let result = crate::colonies::order(w, t)?;
            w.living.as_mut().unwrap().sailed = Some(w.month);
            Ok(result)
        }
        BreakAway => {
            let ours = w.tribes[t].id;
            let mother = w.colonies.bonds[&ours].mother;
            crate::colonies::break_away(w, ours, mother, id);
            Ok(format!("You broke with the {}", people(mother)))
        }
        Hear(yes) => {
            w.living.as_mut().unwrap().cases.automatic = !yes;
            if !yes { crime::hearing::leave(w, true); }
            Ok(if yes { "You will hear cases yourself" } else { "You left judgment to custom" }.into())
        }
        Guilty(n) | Acquit(n) | Repay(n) => Ok(crime::hearing::answer(w, n, deed)),
        Feast => Ok(format!("You fed {} guests", patronage::feast(w, t, id)?)),
        Move(c) | House(c) => {
            let head = w.sim(id).partner.filter(|_| w.sim(id).is_female()).unwrap_or(id);
            let house = intertribal::household(w, t, head);
            for &x in &house { w.sim_mut(x).camp = c; }
            if let House(_) = deed {
                let h = *w.sim(head).homes.iter().find(|h| h.cell as usize == c && h.stands()).unwrap();
                homes::house_them(w, &house, &h);
                return Ok("You moved into your house".into());
            }
            Ok("You moved your household to another camp".into())
        }
        Peace(b) | Breach(b) | Free(b) | Defy(b) | Submit(b) | Match(b, ..) | Decline(b, _) => abroad::give(w, t, b, deed, offer),
        Demand(other) => {
            let b = w.tribe_index(other).unwrap();
            let pays = w.living_rng.gen_bool(offer.odds.unwrap());
            crate::tribute::answered(w, t, b, pays);
            Ok(if pays { format!("The {} will pay you tribute", people(other)) } else { format!("The {} would not pay you", people(other)) })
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
            let hiring = l.hire.is_some();
            let before = w.stats.mercenaries.attacks;
            intertribal::lead(w, t, b, id, aim, l.strength)?;
            let help = if hiring && w.stats.mercenaries.attacks == before {
                w.living.as_mut().unwrap().hire = None;
                ". No band could be hired"
            } else { "" };
            let won = w.chronicle[mark..].iter().any(|e| e.tribe == w.tribes[t].id && e.battle.as_ref().is_some_and(|b| b.won));
            w.living.as_mut().unwrap().aims[9] |= won;
            Ok(format!("You called your people against the {}{help}", people(other)))
        }
        _ if abroad_fight(w, l, t, deed) => at_home(w, id, deed, offer),
        _ => {
            w.activate(t);
            let answer = at_home(w, id, deed, offer);
            w.activate(t);
            answer
        }
    }
}

pub(crate) fn settle(w: &mut World) {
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

// A sentence may start a fight, call witnesses, bind a debtor or lead to a funeral.
// Give those paths dice from the life, leaving the usual streams where they were.
fn own_dice<T>(w: &mut World, f: impl FnOnce(&mut World) -> T) -> T {
    macro_rules! borrow {
        ($($stream:ident),*) => {{
            $(let $stream = std::mem::replace(&mut w.$stream, ChaCha8Rng::seed_from_u64(w.living_rng.r#gen()));)*
            let answer = f(w);
            settle(w);
            $(w.$stream = $stream;)*
            answer
        }};
    }
    borrow!(rng, wrongs_rng, courts_rng, procedure_rng, nobility_rng, vice_rng, warband_rng, bondage_rng,
        guards_rng, civil_rng, ancestor_rng, sacrifice_rng, witchcraft_rng, roles_rng, afterlife_rng, reputation_rng,
        guild_rng, household_rng, belief_rng, feud_rng, epithets_rng, interest_rng, statecraft_rng, recourse_rng)
}

pub(crate) fn act(w: &mut World, act: Act) -> Result<(), String> {
    if let Act::Live(id) = act && w.living.as_ref().is_some_and(|l| Some(l.who) != id)
        && id.is_none_or(|x| home(w, x).is_some() && w.sim(x).is_born() && w.sim(x).alive) {
        finish_cases(w);
    }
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
            if !vice::of_age(w.sim(id)) {
                let line = format!("You are {}. You may court and marry from eighteen", years(w.sim(id)));
                w.living.as_mut().unwrap().tidings.push((w.month, 0, line));
            }
        }
        Act::Do(d) => {
            let days = visit::days(w, d);
            let away = w.living.as_ref().is_some_and(|l| l.away.is_some());
            let said = if away || bout::is_move(d) || matches!(d, Visit(_) | Escape | SellSelf | Guilty(_) | Repay(_) | Acquit(_) | Defy(_) | Hear(false)) {
                check(w, d)?;
                own_dice(w, |w| do_deed(w, d))?
            } else { do_deed(w, d)? };
            let l = w.living.as_mut().unwrap();
            if !bout::is_move(d) && l.bout.as_ref().is_some_and(|b| b.done.is_some()) { l.bout = None; }
            l.spent += days;
            l.said = Some(said.clone());
            // Everyday things, and every blow of a fight, would crowd the births and deaths out of the story.
            let blow = bout::is_move(d) && l.bout.as_ref().is_some_and(|b| b.done.is_none());
            if !d.everyday() && !blow { l.tidings.push((w.month, 0, said)); }
            settle(w);
            moments::answered(w, d);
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

const AIMS: [&str; 13] = [
    "Marry", "Raise a child to grow up", "Master a craft", "Learn ten techniques", "Own a house",
    "Be among the ten most respected", "Lead a gang", "Lead a warband", "Lead your people", "Win a war", "Reach sixty",
    "Have another people pay you tribute", "Rule every people there is",
];

pub(crate) fn robbed(w: &mut World, victim: SimId) {
    let Some(l) = &w.living else { return };
    if w.sim(l.who).alive && (l.who == victim || household::anytime(w, l.who) == victim) {
        w.living.as_mut().unwrap().tidings.push((w.month, -1, "Someone stole from your household".into()));
    }
}

// Follow the same two stores as the page. Count only food that actually left them.
pub(crate) fn spent_food(w: &mut World, id: SimId, store: f32, grain: f32, why: &'static str) {
    let Some(l) = &mut w.living else { return };
    let food = if l.last.keeper == id { store } else { 0.0 } + if l.last.grain == id { grain } else { 0.0 };
    if food > 0.0 { *l.spent_food.entry(why).or_default() += food; }
}

fn provisions(w: &World, s: &Sim) -> (SimId, SimId, f32) {
    let keeper = household::anytime(w, s.id);
    let grain = farm::grain_keeper(w, s.id).unwrap_or(s.id);
    (keeper, grain, w.sim(keeper).store + w.sim(grain).grain)
}

fn remember(w: &World, s: &Sim) -> Memory {
    let t = home(w, s.id).map(|i| &w.tribes[i]);
    let (keeper, grain, food) = if s.alive && t.is_some() { provisions(w, s) } else { (s.id, s.id, 0.0) };
    Memory {
        month: w.month, keeper, grain, food,
        followers: t.into_iter().flat_map(|t| w.tribe_population(t)).filter(|b| b.alive && b.is_adult() && b.patron == Some(s.id)).map(|b| b.id).collect(),
        tribe: t.map_or(s.tribe, |t| t.id),
        chief: t.and_then(|t| t.chief),
        family: family(w, s),
        mates: marriage::mates(s).collect(),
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

/// How a marriage ended with both of them alive, as far as whoever is played can tell.
fn parting(w: &World, a: &Sim, b: &Sim) -> String {
    let betrayed = |s: &Sim, by: SimId| s.grudges.iter().any(|g| g.against == by && g.cause == violence::Cause::Betrayed);
    let x = person(b.id);
    if home(w, a.id) != home(w, b.id) { format!("You and {x} were parted, and no longer live among the same people") }
    else if let Some(y) = b.partner.filter(|&y| b.is_female() && y != a.id) { format!("{x} left you for {}", person(y)) }
    else if betrayed(a, b.id) { format!("You and {x} parted, over someone {x} had been with") }
    else if betrayed(b, a.id) { format!("{x} left you, over someone you had been with") }
    else { format!("You and {x} drifted apart and are no longer married") }
}

fn news(w: &World, l: &mut Living, now: &Memory) {
    let old = &l.last;
    let s = w.sim(l.who);
    let mut tell = |good, calls, line| {
        l.tidings.push((w.month, good, line));
        l.calls |= calls;
    };
    if s.alive {
        for &x in old.followers.difference(&now.followers) {
            let b = w.sim(x);
            let why = if !b.alive { petitioner::ended(b.death).to_string() }
                else if home(w, x) != home(w, s.id) { "is no longer among your people".into() }
                else if let Some(p) = b.patron { format!("now follows {}", person(p)) }
                else { "stopped following you".into() };
            tell(-1, true, format!("{} {why}", person(x)));
        }
        let drop = old.food - now.food;
        if now.month > old.month && drop >= 2.0 && drop >= old.food * 0.25 {
            let mut reasons = Vec::new();
            if old.keeper != now.keeper {
                reasons.push(if now.keeper == s.id { format!("you now keep your own store apart from {}", person(old.keeper)) }
                    else { format!("you now eat at the hearth of {}", person(now.keeper)) });
            }
            for (why, amount) in &l.spent_food {
                if *amount >= 0.1 { reasons.push(format!("{amount:.1} {why}")); }
            }
            let eaten: f32 = w.tribe_population(w.tribe_around(s.id)).filter(|b| b.alive && household::anytime(w, b.id) == old.keeper).map(|b| b.ate).sum();
            let accounted = l.spent_food.values().sum::<f32>();
            if old.keeper != now.keeper || accounted >= drop * 0.25 || drop > eaten + 1.0 {
                let why = if reasons.is_empty() { "where the rest went is unknown".into() } else { reasons.join(", ") };
                tell(-1, true, format!("Household food fell from {:.1} to {:.1} months of food for one person. This month, {why}", old.food, now.food));
            }
        }
    }
    for x in old.family.difference(&now.family).copied().filter(|&x| !w.sim(x).alive) {
        tell(-1, true, format!("{} {}", person(x), petitioner::ended(w.sim(x).death)));
    }
    if s.alive {
        for &x in old.mates.difference(&now.mates).filter(|&&x| w.sim(x).alive) { tell(-1, true, parting(w, s, w.sim(x))); }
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
        tell(0, true, now.chief.map_or_else(|| "Your people have no ruler".into(), |c| format!("{} now leads your people", person(c))));
    }
    for (i, &k) in now.skills.iter().enumerate() {
        if k > old.skills[i] { tell(1, false, format!("Your {} reached {} in a hundred", skills::NAMES[i], k * 10)); }
    }
    for k in Tech::ALL {
        if tech::knows(now.knows & !old.knows, k) { tell(1, false, format!("You learned {}", k.name())); }
    }
    let ours: Vec<_> = old.family.union(&now.family).copied().chain([s.id]).collect();
    for e in w.chronicle.iter().skip(old.mark) {
        if l.cases.hides(e) { continue; }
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
    if l.bout.as_ref().is_some_and(|b| b.done.is_none() && (!s.alive || !w.sim(b.foe).alive ||
        l.away.map_or_else(|| !camp::within_reach(w, id, b.foe) || home(w, id) != home(w, b.foe), |c| w.sim(b.foe).camp != c))) {
        l.bout = None;
    }
    if l.last.tribe != now.tribe { l.ballot = Ballot::default(); }
    let rules = home(w, id).filter(|&t| s.alive && w.tribes[t].chief == Some(id)).map(|t| w.tribes[t].id);
    if l.refuse_march != sworn_leader(w, id) { l.refuse_march = None; }
    if l.hire != rules || !crate::mercenaries::on(w) { l.hire = None; }
    if l.persecute != rules { l.persecute = None; }
    if l.recruit != rules || rules.is_some_and(|people| !w.armies.iter().any(|a| a.serves == people)) { l.recruit = None; }
    l.last = now;
    l.spent_food.clear();
    let mut seen = BTreeSet::new();
    l.tidings.retain(|(m, _, line)| seen.insert((*m, line.clone())));
    l.tidings.drain(..l.tidings.len().saturating_sub(60));
    if let Some(t) = home(w, id).filter(|_| s.alive) {
        let tribe = &w.tribes[t];
        l.suitors.retain(|&x| tribe.members.contains(&x) && could_wed(w, s, w.sim(x)));
        let done = [
            s.partner.is_some(), s.children.iter().any(|&x| w.sim(x).is_adult()), s.skills[..skills::FIGHTING].iter().any(|&n| n >= 0.8),
            s.knows.count_ones() >= 10, s.homes.iter().any(|h| h.stands()), s.is_adult() && rank(w, s).0 <= 10, bosses::gang_of(w, id).is_some(),
            warbands::led_by(w, id).is_some(), tribe.chief == Some(id), false, years(s) >= 60,
            tribe.chief == Some(id) && crate::tribute::under(w, tribe.id).0 > 0, rules_all(w, s, l.aims[9]),
        ];
        if done[12] && !l.aims[12] {
            l.calls = true;
            l.tidings.push((w.month, 1, "You rule every people there is".into()));
        }
        for (ever, now) in l.aims.iter_mut().zip(done) { *ever |= now; }
        l.gods.clear();
        if w.cfg.belief {
            for i in std::iter::once(t).chain(intertribal::neighbours_of(w, t)) {
                let tribe = &w.tribes[i];
                l.gods.extend(w.tribe_population(tribe).filter(|s| s.alive).flat_map(pantheon::gods).map(|g| g.0));
                l.gods.extend(tribe.pantheon.iter().map(|g| g.god));
            }
        }
        let voyage = (crate::colonies::on(w) && tribe.chief == Some(id)).then(|| crate::colonies::voyage(w, t).ok()).flatten();
        w.activate(t);
        choices(w, &mut l);
        l.election = crate::citizens::prospects(w, id);
        if l.election.is_none() { l.ballot = Ballot::default(); }
        let s = w.sim(id);
        let mind = 0.5 * ((s.t(Trait::Inventiveness) / 100.0) as f64 + (s.t(Trait::Intelligence) / 100.0) as f64);
        l.ideas = tech::tinkering(w).into_iter().filter(|&(k, need)| !tech::knows(s.knows, k) && s.knows & need == need)
            .map(|(k, _)| (k, (tech::chance_of(w, mind, k) * tech::suited(w, id, k)).min(1.0))).collect();
        l.seat = None;
        if w.tribe.chief == Some(id) {
            let f = social::Factions::build(w);
            rule::weigh(w, &mut l, &f);
            l.orders.party = voyage.is_some_and(|(camp, grown, ..)| crate::colonies::party(w, &f, camp, grown).is_some());
            l.strength = f.pos_of(id).map_or(0.0, |i| f.at_war(w, i) + warbands::sworn_strength(w, &f, i, &[]));
            f.release(w);
        } else if s.is_adult() && !s.sits_out && w.tribe.chief.is_none_or(|c| camp::same(w, id, c) || camp::gathered(w)) {
            l.seat = politics::odds_of_seat(w, id);
        }
        w.activate(t);
        if let Some(c) = l.away && let Some(b) = visit::host(w, c).filter(|&b| b != t) {
            for x in w.tribe_population(&w.tribes[b]).filter(|x| x.alive && x.is_adult() && x.camp == c) {
                l.risks.insert(x.id, (duel(w, w.sim(id), x), String::new(), "Their people may hold it against yours.".into()));
            }
        }
    } else {
        l.ballot = Ballot::default();
        l.ran = false;
        l.withhold = false;
        l.election = None;
        l.sailed = None;
        l.orders.party = false;
    }
    w.living = Some(l);
}

pub(crate) fn nightfall(w: &mut World) {
    if w.living.as_ref().and_then(|l| l.bout.as_ref()).is_some_and(|b| b.done.is_none()) {
        let id = w.living.as_ref().unwrap().who;
        if let Some(t) = home(w, id) {
            let said = own_dice(w, |w| {
                let abroad = abroad_fight(w, w.living.as_ref().unwrap(), t, Yield);
                if !abroad { w.activate(t); }
                let said = bout::play(w, id, Yield);
                if !abroad { w.activate(t); }
                said
            });
            w.living.as_mut().unwrap().tidings.push((w.month, 0, said));
        }
    }
    finish_cases(w);
}

pub(crate) fn died(l: &mut Living, id: SimId) {
    if l.who == id { l.away = None; }
    if l.who == id || l.bout.as_ref().is_some_and(|b| b.foe == id) { l.bout = None; }
}

pub(crate) fn finish_cases(w: &mut World) {
    if w.living.as_ref().is_some_and(|l| !l.cases.empty()) { crime::hearing::leave(w, true); }
}

pub(crate) fn month(w: &mut World) {
    let waiting = crime::hearing::leave(w, false);
    let l = w.living.as_mut().unwrap();
    l.bout = None;
    l.away = None;
    l.abroad = std::mem::take(&mut l.abroad).next();
    l.said = None;
    if l.last.dead { l.calls = false; return; }
    moments::close(w);
    let l = w.living.as_mut().unwrap();
    l.ran = false;
    l.spent = 0;
    l.tended.clear();
    l.calls = std::mem::take(&mut l.proposed) || waiting > 0;
    if waiting > 0 {
        let what = if waiting == 1 { "One case waits".into() } else { format!("{waiting} cases wait") };
        l.tidings.push((w.month, 1, format!("{what} for your judgment under Deeds")));
    }
    for r in l.regard.values_mut() { *r *= 0.985; }
    update(w, false);
    moments::raise(w);
}

// ---- What the page is told ----

fn offers(w: &World, deeds: impl IntoIterator<Item = Deed>) -> String {
    list(deeds, |d| one_offer(w, d))
}

fn one_offer(w: &World, d: Deed) -> String {
    let (offer, no) = match check(w, d) {
        Ok(o) => (o, None),
        Err(why) => (Offer::default(), Some(text(&why))),
    };
    format!(r#"{{"act":{},"label":{},"days":{},"odds":{},"says":{},"no":{},"on":{}}}"#,
        text(&format!("do {d}")), text(&d.label(w)), visit::days(w, d), or_null(offer.odds.map(|p| p * 100.0)), text(&offer.says), or_null(no), offer.on)
}

fn mine(w: &World, s: &Sim) -> String {
    let mut days = Vec::new();
    if s.is_adult() { days.extend([Train, Ponder]); }
    days.extend((0..skills::FIGHTING).map(Hone));
    let mut groups = Vec::new();
    if w.tribe_around(s.id).chief == Some(s.id) {
        groups.push(("Your rule", rule::deeds(w)));
        if crate::armies::on(w) { groups.push(("Standing army", vec![RaiseArmy, Disband])); }
        if crate::mercenaries::on(w) {
            let mut orders = vec![Hire, CancelHire];
            if crate::companies::on(w) { orders.push(Company); }
            groups.push(("Soldiers for hire", orders));
        }
        if crate::pricefix::on(w) { groups.push(("Grain market", vec![Cap, Lift])); }
        if w.cfg.belief { groups.push(("Other faiths", vec![Persecute, Tolerate])); }
        if crate::temple_politics::on(w) { groups.push(("The temple", TEMPLE.to_vec())); }
        if crate::colonies::on(w) { groups.push(("Over the sea", vec![Sail, BreakAway])); }
    }
    let cases = w.living.as_ref().unwrap().cases.deeds(w);
    if cases.len() > 1 || w.living.as_ref().unwrap().cases.automatic || s.is_adult() && w.tribe_around(s.id).chief == Some(s.id) {
        groups.push(("Cases to hear", cases));
    }
    if s.is_bound(w.month) || s.bond.is_some() || crate::kidnap::held(w, s.id) {
        groups.push(("Captivity", vec![Escape]));
    }
    groups.push(("Your days", days));
    if s.is_adult() {
        let mut ties = vec![Feast, Band];
        // Leave out what nobody in this place could do yet. A command for it still gets its reason.
        let (l, tribe) = (w.living.as_ref().unwrap(), w.tribe_around(s.id));
        if crate::oaths::on(w) && (tribe.chiefdom || tribe.chief.is_some()) {
            ties.push(Withhold);
            if tribe.chief.is_some_and(|c| c != s.id && !crate::oaths::bound_to(w, s.id, c)) { ties.push(Swear); }
        }
        if sworn_leader(w, s.id).is_some() { ties.push(if l.refuse_march.is_some() { March } else { RefuseMarch }); }
        if l.election.is_some() { ties.extend([Stand, Vote(true), Vote(false)]); }
        if tribe.chief != Some(s.id) && (tribe.chief.is_some() || l.seat.is_some()) { ties.push(Seat); }
        if s.patron.is_some() { ties.push(Alone); }
        if crews::of(w, s.id).is_some() { ties.push(QuitGang); }
        if warbands::of(w, s.id).is_some() { ties.push(QuitWarband); }
        groups.push(("Your standing", ties));
        for head in ["Home and land", "Trade", "Pleasures"] {
            let actions: Vec<_> = w.living.as_ref().unwrap().choices.get(&None).into_iter().flatten().map(|x| x.0).filter(|d| match d {
                TempleGift | Blessing | Tax | Exempt | Plunder | Penance => false,
                SellSelf => s.starvation > 0.0,
                Pray(_) | Adopt(_) | Leave(_) | Give(_) | Priest | Resign => false,
                Drink | Play => head == "Pleasures",
                Guild | Depart | Make(_) => head == "Trade",
                _ => head == "Home and land",
            }).collect();
            if !actions.is_empty() { groups.push((head, actions)); }
        }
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
    if a.starvation > 0.0 && household::owner(w, a.id) != household::owner(w, x) { deeds.push(Beg(x)); }
    deeds.extend(Tech::ALL.into_iter().filter(|&k| tech::knows(b.knows, k) && tech::can_learn(a.knows, k)).take(3).map(|k| Learn(x, k)));
    if a.is_adult() && b.ill_until > w.month && camp::within_reach(w, a.id, x) { deeds.push(Tend(x)); }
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
        if crews::of(w, x).is_none() && warbands::of(w, x).is_none() && warbands::of(w, a.id).is_none() { deeds.push(Recruit(x)); }
        if bosses::gang_of(w, a.id).is_some() { deeds.extend([Rob(x), Press(x)]); }
        if household::anytime(w, a.id) != household::anytime(w, x) { deeds.push(Steal(x)); }
    }
    deeds.extend([Fight(x), Challenge(x)]);
    deeds.extend(l.choices.get(&Some(x)).into_iter().flatten().map(|x| x.0));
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
    let mut near: Vec<_> = w.tribe_population(&w.tribes[t]).filter(|b| b.alive && b.id != id && l.away.is_none_or(|c| c == b.camp)).map(|b| {
        let x = b.id;
        let r = regard(w, l, x);
        let group = if l.suitors.contains(&x) { 0 }
            else if l.last.family.contains(&x) || b.ill_until > w.month && household::hearth(w, x) == household::hearth(w, id) { 1 }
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
        let mut young: Vec<_> = w.tribe_population(t).filter(|s| s.alive && s.is_adult() && years(s) <= 45 && (vice::of_age(s) || s.partner.is_none()) && t.chief != Some(s.id)
            && !crate::nobility::noble(w, s.id) && !specialists::is_priest(s) && !s.is_bound(w.month)).collect();
        // The young first. Founders are all sixteen, and for years there is nobody else. Whoever
        // is under eighteen comes last, unwed, and may not court or marry till then.
        young.sort_by_key(|s| (!vice::of_age(s), years(s).saturating_sub(25).div_ceil(5), (s.id ^ (w.month / 12)).wrapping_mul(0x9e37_79b9)));
        for (i, s) in young.into_iter().take(6).enumerate() { choices.push((i, t.id, s)); }
    }
    choices.sort_by_key(|&(i, tribe, _)| (i, tribe));
    list(choices.into_iter().take(6), |(_, t, s)| format!(r#"{{{},"tribe":{t},"cell":{}}}"#, identity(w, names, s), cell(s)))
}

fn holds(w: &World, s: &Sim) -> String {
    let (owner, _, food) = provisions(w, s);
    let need: f32 = w.tribe_population(w.tribe_around(s.id)).filter(|b| b.alive && household::anytime(w, b.id) == owner).map(|b| crate::food::need(w, b.id)).sum();
    let goods = list(Artifact::ALL.into_iter().filter(|&k| s.goods[k as usize] > 0), |k| format!("[{},{}]", text(k.name()), s.goods[k as usize]));
    let animals = list(s.herd.iter().enumerate().filter(|&(_, &n)| n > 0.0), |(i, n)| format!("[{},{n}]", text(crate::herds::NAMES[i])));
    let knows = list(Tech::ALL.into_iter().filter(|&k| tech::knows(s.knows, k)), |k| text(k.name()));
    let plots: u32 = s.fields.iter().map(|f| f.plots).sum();
    format!(r#"{{"food":{food},"lasts":{},"coin":{},"goods":{goods},"animals":{animals},"plots":{plots},"knows":{knows}}}"#, food / need.max(0.1), s.coin)
}

/// Every other people pays theirs, themselves or through another, or is gone. A chief who never won
/// anything and only happens to be the last one rules nobody else.
fn rules_all(w: &World, s: &Sim, won: bool) -> bool {
    let t = w.tribe_around(s.id);
    let (under, others) = crate::tribute::under(w, t.id);
    s.alive && t.chief == Some(s.id) && under == others && (under > 0 || won)
}

fn standing(w: &World, names: &Names, s: &Sim) -> String {
    let (rank, of, followers) = rank(w, s);
    let t = w.tribe_around(s.id);
    let won = w.living.as_ref().is_some_and(|l| l.aims[9]);
    let title = if rules_all(w, s, won) { Some(if s.is_female() { "empress" } else { "emperor" }) }
        else if t.chief == Some(s.id) { Some(crate::statecraft::title(w, t.state.regime, s.id)) }
        else if let Some(title) = crate::honors::title(w, s.id) { Some(title) }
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
        near = around(w, l, &names, l.away.and_then(|c| visit::host(w, c)).unwrap_or(t));
        let neighbours = intertribal::neighbours_of(w, t);
        let ours = w.tribes[t].id;
        nations = list(crate::tribute::others(w, ours), |(b, other)| {
            let id = other.id;
            let lords = crate::tribute::lords(w, id);
            let pays = lords.contains(&ours);
            let status = if pays {
                if w.tribes[t].chief == Some(s.id) { "pay you".into() } else { "pay your people".into() }
            } else if let Some(i) = lords.first().and_then(|&x| w.tribe_index(x)) {
                format!("pay the {}", w.tribes[i].name)
            } else if lords.is_empty() { "free".into() } else { "pay another people".into() };
            let n = w.tribe_population(other).filter(|b| b.alive).count();
            let close = neighbours.contains(&b);
            let says = format!("{n} people · {status}{}", if close { "" } else { " · out of reach" });
            let deeds = if close && s.is_adult() { offers(w, abroad::deeds(w, l, t, b).into_iter().chain([Raid(id), Seize(id), Conquer(id), Demand(id), Join(id)])) } else { "[]".into() };
            format!(r#"{{"id":{id},"name":{},"says":{},"pays":{pays},"deeds":{deeds}}}"#, text(&other.name), text(&says))
        });
        if s.is_adult() {
            places = list(camps(w, t, s.id), |(c, n)| format!(r#"{{"cell":{c},"says":"{n} people live here","deeds":{}}}"#, offers(w, [Move(c)])));
        }
    }
    let aims = list(AIMS.into_iter().zip(l.aims), |(a, done)| format!("[{},{done}]", text(a)));
    let told = |s: &str, m| text(&names.told(s, m, None));
    let tidings = list(l.tidings.iter().rev().take(60), |(m, good, line)| format!("[{m},{good},{}]", told(line, *m)));
    format!(r#","lives":[],"life":{{"who":{},"name":{},"woman":{},"age":{},"tribe":{},"cell":{},"since":{},"line":{},"rows":{},"over":{},"before":{},"days":{},"most_days":{},"calls":{},"said":{},"body":{},"traits":{},"skills":{},"holds":{},"standing":{},"deeds":{},"people":{},"peoples":{},"gods":{},"places":{},"aims":{},"tidings":{},"away":{},"moments":{},"bout":{}}}"#,
        s.id, called(&names, w, s.id), s.is_female(), years(s), l.last.tribe, cell(s), l.since, text(described(&life.line)), rows, over, before, DAYS - l.spent, DAYS, l.calls,
        or_null(l.said.as_ref().map(|x| told(x, w.month))), body, traits, skills, holds(w, s), standing(w, &names, s), deeds, near, nations, gods(w, l, s), places, aims, tidings, or_null(l.away), moments::show(w, l, &names), l.bout.as_ref().is_some_and(|b| b.done.is_none()))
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

    pub(super) fn world() -> (World, Vec<SimId>) {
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

    fn village() -> (World, Vec<SimId>) {
        let (mut w, m) = world();
        w.cfg.free_prices = false;
        let cell = w.sim(m[0]).camp;
        let tribe = w.tribes[0].id;
        for &x in &m {
            let s = w.sim_mut(x);
            s.store = 12.0;
            s.grain = 3.0;
            s.starvation = -0.8;
            s.knows |= tech::with(&[Tech::Cultivation, Tech::Husbandry, Tech::Bow, Tech::Coinage]);
        }
        w.sim_mut(m[0]).coin = 9.0;
        w.sim_mut(m[0]).skills[skills::CRAFTING] = 1.0;
        w.sim_mut(m[1]).goods[Artifact::Bow as usize] = 2;
        w.sim_mut(m[1]).herd[0] = 40.0;
        w.sim_mut(m[1]).beer = 4.0;
        w.houses.push(vice::House { trade: vice::Trade::Tavern, keeper: m[1], tribe, cell, opened: 0, closed: None, takings: 0.0, last: 0 });
        w.activate(0);
        guilds::form(&mut w, guilds::GuildKind::Craft, m[2], &m[3..5]);
        w.activate(0);
        (w, m)
    }

    #[test]
    fn you_hear_how_a_marriage_ended_unless_you_ended_it() {
        let (mut w, m) = village();
        let id = *m.iter().find(|&&x| !w.sim(x).is_female()).unwrap();
        let wives: Vec<_> = m.iter().copied().filter(|&x| w.sim(x).is_female()).take(2).collect();
        let other = *m.iter().find(|&&x| x != id && !w.sim(x).is_female()).unwrap();
        for &x in &m { w.sim_mut(x).partner = None; w.sim_mut(x).wives.clear(); }
        marriage::marry(&mut w, id, wives[0]);
        play(&mut w, id);
        marriage::unpair(&mut w, id, wives[0]);
        marriage::marry(&mut w, other, wives[0]);
        update(&mut w, false);
        let told = |w: &World, what: &str| w.living.as_ref().unwrap().tidings.iter().filter(|t| t.2.contains(what)).count();
        assert_eq!(told(&w, &format!("{} left you for {}", person(wives[0]), person(other))), 1);
        marriage::marry(&mut w, id, wives[1]);
        update(&mut w, false);
        do_now(&mut w, Part(wives[1]));
        assert_eq!(told(&w, "drifted apart") + told(&w, &format!("{} left you", person(wives[1]))), 0);
        assert_eq!(told(&w, &format!("You parted from {}", person(wives[1]))), 1);
    }

    #[test]
    fn deeds_nobody_here_could_do_are_left_off_the_page() {
        let (mut w, m) = world();
        w.tribes[0].chief = None;
        w.tribes[0].chiefdom = false;
        play(&mut w, m[0]);
        let page = shown(&w);
        for act in ["do stand", "do vote yes", "do swear", "do refuse oath", "do march", "do sell myself", "do hear custom"] {
            assert!(!page.contains(&format!(r#""act":"{act}""#)), "{act}");
        }
        assert!(check(&w, Swear).is_err());
    }

    #[test]
    fn a_prayer_an_offering_and_a_change_of_heart() {
        let (mut w, m) = village();
        let id = m[0];
        play(&mut w, id);
        let first = w.sim(id).faith;
        let other = *w.living.as_ref().unwrap().gods.iter().find(|&&g| pantheon::share(w.sim(id), g) == 0.0).unwrap();
        do_now(&mut w, Adopt(other));
        let share = pantheon::share(w.sim(id), other);
        assert!(share > 0.0);
        do_now(&mut w, Pray(other));
        assert!(pantheon::share(w.sim(id), other) > share);
        let food = w.sim(id).store;
        do_now(&mut w, Give(other));
        assert!(w.sim(id).store < food && w.stats.pantheon.offered > 0.0);
        do_now(&mut w, Leave(other));
        assert_eq!(pantheon::share(w.sim(id), other), 0.0);
        assert!(pantheon::share(w.sim(id), first) > 0.0);
        w.sim_mut(id).ill_until = w.month + 3;
        w.sim_mut(id).sits_out = true;
        do_now(&mut w, Pray(first));
        assert!(w.sim(id).vow.is_some());
        assert!(check(&w, Pray(first)).is_err());
        w.month += 4;
        w.activate(0);
        pantheon::tribe_month(&mut w);
        w.activate(0);
        assert!(w.sim(id).vow.is_none());
        assert!(w.stats.pantheon.answered > 0);
    }

    #[test]
    fn a_house_and_a_crop_take_work() {
        let (mut w, m) = village();
        let id = m[0];
        w.activate(0);
        w.month = (farm::SOWING + 12 - farm::local_month(&w)) % 12;
        w.activate(0);
        play(&mut w, id);
        do_now(&mut w, Clear);
        do_now(&mut w, Sow);
        assert!(w.sim(id).fields.iter().any(|f| f.sown.is_some()));
        let (mut w, m) = village();
        play(&mut w, m[0]);
        do_now(&mut w, Build);
        assert!(w.sim(m[0]).homes[0].done > 0.0);
        assert!(w.stats.homes.work > 0.0);
    }

    #[test]
    fn goods_food_and_stock_change_hands() {
        let (mut w, m) = village();
        let (id, x) = (m[0], m[1]);
        play(&mut w, id);
        do_now(&mut w, Buy(x, Ware::Goods(Artifact::Bow)));
        assert_eq!(w.sim(id).goods[Artifact::Bow as usize], 1);
        do_now(&mut w, Sell(m[2], Ware::Goods(Artifact::Bow)));
        assert_eq!(w.sim(m[2]).goods[Artifact::Bow as usize], 1);
        let had = w.sim(id).coin;
        do_now(&mut w, Buy(x, Ware::Food));
        assert!(w.sim(id).coin < had);
        do_now(&mut w, Sell(x, Ware::Food));
        assert_eq!(w.sim(id).coin, had);
        do_now(&mut w, Buy(x, Ware::Animal(0)));
        assert_eq!(w.sim(id).herd[0], 1.0);
        let food = w.sim(id).store;
        do_now(&mut w, Slaughter(0));
        assert!(w.sim(id).store > food && w.sim(id).herd[0] == 0.0);
        do_now(&mut w, Make(Artifact::Bow));
    }

    #[test]
    fn a_craftsman_can_ask_for_a_place_and_leave_it() {
        let (mut w, m) = village();
        play(&mut w, m[0]);
        for _ in 0..50 {
            do_now(&mut w, Guild);
            if guilds::of(&w, m[0]).is_some() { break; }
            w.living.as_mut().unwrap().spent = 0;
        }
        do_now(&mut w, Depart);
        assert!(guilds::of(&w, m[0]).is_none());
    }

    #[test]
    fn beer_and_stakes_are_for_grown_people() {
        let (mut w, m) = village();
        play(&mut w, m[0]);
        do_now(&mut w, Drink);
        assert_eq!(w.stats.taverns.evenings, 1);
        do_now(&mut w, Play);
        assert_eq!(w.stats.vice.games + w.stats.vice.cheats, 1);
        w.sim_mut(m[1]).age = ages::BIRTH + 17 * 12;
        play(&mut w, m[1]);
        for d in [Drink, Play] { assert!(check(&w, d).is_err()); }
    }

    #[test]
    fn a_priest_needs_somebody_to_keep_them() {
        let (mut w, m) = world();
        let (chief, id) = (m[1], m[0]);
        w.tribes[0].chiefdom = true;
        w.tribes[0].chief = Some(chief);
        w.tribes[0].customs[crate::culture::FAITH] = 1.0;
        w.cfg.household_stores = false;
        w.sim_mut(m[2]).patron = Some(chief);
        w.sim_mut(chief).store = 500.0;
        w.sim_mut(id).faith = w.tribes[0].faith;
        w.sim_mut(id).norms[crate::culture::FAITH] = 1.0;
        play(&mut w, id);
        assert!(check(&w, Priest).unwrap().odds.is_some());
        for _ in 0..30 {
            do_now(&mut w, Priest);
            if specialists::is_priest(w.sim(id)) { break; }
            w.living.as_mut().unwrap().spent = 0;
        }
        assert_eq!(w.sim(id).retainer_of, Some(chief));
        do_now(&mut w, Resign);
        assert!(!specialists::is_priest(w.sim(id)));
    }

    #[test]
    fn trying_to_catch_a_herd_depends_on_the_ground() {
        let (mut w, m) = world();
        let id = m[0];
        w.sim_mut(id).knows |= tech::with(&[Tech::Husbandry]);
        w.sim_mut(id).brought = 0.05;
        play(&mut w, id);
        assert!(check(&w, Tame).unwrap().odds.unwrap() > 0.0);
        do_now(&mut w, Tame);
        assert_eq!(w.stats.herds_tamed > 0, herds::has_any(&w.sim(id).herd));
    }

    #[test]
    fn move_under_a_roof_you_own() {
        let (mut w, m) = world();
        let id = m[0];
        let c = w.tribes[0].cells[1];
        w.sim_mut(id).homes.push(homes::Home { cell: c as u32, make: homes::Make::Hut, size: 3.0, done: 1.0, state: 1.0, hires: false });
        play(&mut w, id);
        do_now(&mut w, House(c));
        assert_eq!(w.sim(id).camp, c);
        assert!(w.sim(id).roof > 0.0);
    }

    #[test]
    fn tending_the_sick_shortens_an_illness_and_may_pass_it_on() {
        let (mut shorter, mut caught) = (0, 0);
        for seed in 0..40 {
            let (mut w, m) = village();
            w.living_rng = ChaCha8Rng::seed_from_u64(seed);
            w.disease_rng = ChaCha8Rng::seed_from_u64(seed);
            w.sim_mut(m[0]).skills[skills::HEALING] = 0.1;
            w.strains.push(crate::disease::Strain { deadly: 0.0, catching: 0.5 });
            let until = w.month + 3;
            let s = w.sim_mut(m[1]);
            (s.sick, s.ill_until) = (Some(0), until);
            play(&mut w, m[0]);
            do_now(&mut w, Tend(m[1]));
            shorter += u32::from(w.sim(m[1]).ill_until == until - 1);
            caught += u32::from(w.sim(m[0]).sick.is_some());
            assert!(w.sim(m[0]).skills[skills::HEALING] > 0.1);
            assert!(now(&mut w, Act::Do(Tend(m[1]))).is_some(), "twice in a month");
            assert!(now(&mut w, Act::Do(Tend(m[2]))).is_some(), "someone who is well");
        }
        assert!((1..40).contains(&shorter), "{shorter} of 40 were better for it");
        assert!((1..40).contains(&caught), "{caught} of 40 caught it");
    }

    #[test]
    fn a_shield_takes_more_than_one_month() {
        let (mut w, m) = village();
        let id = m[0];
        w.cfg.war_prep = true;
        w.sim_mut(id).knows = tech::Knowledge::MAX;
        play(&mut w, id);
        let heavy: Vec<_> = Artifact::ALL.into_iter().filter(|&a| a.is_heavy() && check(&w, Make(a)).is_ok()).collect();
        let a = *heavy.first().expect("something heavy to make");
        let had = w.sim(id).goods[a as usize];
        for _ in 0..200 {
            w.sim_mut(id).starvation = -0.8;
            w.living.as_mut().unwrap().spent = 0;
            do_now(&mut w, Make(a));
            if w.sim(id).goods[a as usize] > had { return; }
            assert!(w.sim(id).project.is_some_and(|p| p.progress > 0.0));
        }
        panic!("never finished {}", a.name());
    }

    #[test]
    fn a_saved_judgment_treaty_and_marriage_play_out_the_same_way() {
        let ready = || {
            let (mut w, x, y, t) = neighbours();
            w.cfg.courts = false;
            w.cfg.procedure = false;
            let m = w.tribes[0].members.clone();
            w.activate(0);
            crime::suspected(&mut w, m[4], m[3], m[1], crime::Deed::Grain(1.0));
            w.activate(0);
            foreign_offer(&mut w, 0, 1, Some((x, y)));
            foreign_offer(&mut w, 0, 1, None);
            w.month += 1;
            month(&mut w);
            (w, x, y, t)
        };
        let (mut w, x, y, t) = ready();
        for d in [Guilty(1), Peace(t), Match(t, x, y), Breach(t), Hear(false), Hear(true)] {
            do_now(&mut w, d);
        }
        let story: String = w.god.commands().iter().skip(1).map(|c| format!("{c}\n")).collect();
        let (mut again, ..) = ready();
        god::ordain(&mut again, &god::read(&story).unwrap());
        for _ in 0..12 { w.step(); again.step(); }
        assert!(again.god.deeds.iter().all(|d| d.refused.is_none()));
        assert_eq!(w.fingerprint(), again.fingerprint());
        assert_eq!(shown(&w), shown(&again));
    }

    fn hearing() -> (World, Vec<SimId>) {
        let (mut w, m) = ruler();
        w.cfg.courts = false;
        w.cfg.procedure = false;
        w.cfg.wrongs = true;
        w.sim_mut(m[3]).name = "Hidden culprit".into();
        w.activate(0);
        let v = crime::suspected(&mut w, m[3], m[1], m[2], crime::Deed::Food(2.0));
        assert_eq!(v, crime::Verdict::Waiting(1));
        let tribe = w.tribe.id;
        w.chronicle(ChronicleKind::Blood, 2, tribe, format!("{} took it from {}", person(m[3]), person(m[2])));
        w.activate(0);
        w.month += 1;
        month(&mut w);
        (w, m)
    }

    #[test]
    fn a_royal_judge_can_leave_a_case_to_custom_or_settle_it() {
        for answer in [true, false] {
            let (mut w, m) = seat_taken();
            w.cfg.procedure = false;
            w.cfg.courts = true;
            let judge = m[5];
            w.courts.entry(w.tribes[0].id).or_default().judges.push((judge, 0));
            play(&mut w, judge);
            w.activate(0);
            let v = crime::suspected(&mut w, m[3], m[1], m[2], crime::Deed::Food(2.0));
            w.activate(0);
            assert_eq!(v, crime::Verdict::Waiting(1));
            assert_eq!(w.stats.convictions, 0);
            offered(&w, Acquit(1));
            if answer {
                do_now(&mut w, Acquit(1));
                assert_eq!(w.stats.courts.right[crate::courts::Bench::Crown as usize], 1);
            } else {
                finish_cases(&mut w);
            }
            assert!(check(&w, Guilty(1)).is_err());
        }
    }

    #[test]
    fn a_judge_hears_the_evidence_but_not_who_did_it() {
        let (mut w, m) = hearing();
        let l = w.living.as_ref().unwrap();
        assert!(l.calls && w.stats.convictions == 0);
        let offer = check(&w, Guilty(1)).unwrap();
        assert!(offer.says.contains("suspicion") && offer.says.contains("follows you") && offer.says.contains("chance"));
        assert!(!offer.says.contains("Hidden culprit"));
        assert!(!l.tidings.iter().any(|e| e.2.contains("took it from")));
        assert!(!crate::chronicle::data(&w).contains("took it from"));
        let dice = (w.rng.clone(), w.wrongs_rng.clone(), w.procedure_rng.clone());
        do_now(&mut w, Guilty(1));
        assert_eq!((w.stats.convictions, w.stats.wrongful_convictions), (1, 1));
        assert_eq!(w.sim(m[1]).convictions, 1);
        assert!(check(&w, Acquit(1)).is_err());
        assert!(dice == (w.rng.clone(), w.wrongs_rng.clone(), w.procedure_rng.clone()));
    }

    #[test]
    fn repayment_still_counts_as_a_conviction() {
        let (mut w, m) = hearing();
        let before = w.sim(m[2]).store;
        do_now(&mut w, Repay(1));
        assert_eq!(w.sim(m[2]).store, before + 2.0);
        assert_eq!(w.sim(m[1]).convictions, 1);
        assert_eq!(w.stats.beatings + w.stats.executions + w.stats.exiled, 0);
        assert!(w.living.as_ref().unwrap().said.as_ref().unwrap().contains("make it good"));
    }

    #[test]
    fn a_judge_can_let_someone_go_or_leave_all_cases_to_custom() {
        let (mut w, m) = hearing();
        let before = w.sim(m[2]).grievance;
        do_now(&mut w, Acquit(1));
        assert_eq!(w.stats.convictions, 0);
        assert!(w.sim(m[2]).grievance > before);
        do_now(&mut w, Hear(false));
        w.activate(0);
        assert!(!matches!(crime::denounce(&mut w, m[4], m[2], crime::Deed::Food(0.1)), crime::Verdict::Waiting(_)));
        w.activate(0);
        do_now(&mut w, Hear(true));
        assert!(!w.living.as_ref().unwrap().cases.automatic);
    }

    #[test]
    fn an_unanswered_case_goes_by_the_usual_roll() {
        let (mut w, m) = hearing();
        let (mut other, _) = seat_taken();
        other.cfg.courts = false;
        other.cfg.procedure = false;
        other.cfg.wrongs = true;
        other.month = w.month;
        other.activate(0);
        let v = crime::suspected(&mut other, m[3], m[1], m[2], crime::Deed::Food(2.0));
        other.activate(0);
        finish_cases(&mut w);
        assert_eq!(w.stats.convictions, (v == crime::Verdict::Convicted) as u32);
        assert_eq!(w.sim(m[2]).grievance, other.sim(m[2]).grievance);
        assert!(w.rng == other.rng && w.wrongs_rng == other.wrongs_rng);
        assert!(check(&w, Guilty(1)).is_err());
    }

    #[test]
    fn the_gravest_cases_come_first_and_a_departure_ends_one() {
        let (mut w, m) = hearing();
        w.activate(0);
        for &x in &m[4..8] { crime::denounce(&mut w, x, m[2], crime::Deed::Beating); }
        w.activate(0);
        month(&mut w);
        assert!(check(&w, Guilty(1)).is_err() && check(&w, Guilty(5)).is_ok());
        w.tribes[0].members.retain(|&x| x != m[7]);
        assert!(check(&w, Acquit(5)).is_err());
    }

    fn neighbours() -> (World, SimId, SimId, u32) {
        let (mut w, m) = seat_taken();
        let id = w.tribes[1].id;
        let cell = w.land.neighbours(w.tribes[0].cells[0])[0];
        w.tribes[1].cells.push(cell);
        w.land.owner[cell] = id;
        let (x, y) = (m[2], w.tribes[1].members[1]);
        let chief = w.tribes[1].members[0];
        w.tribes[1].chief = Some(chief);
        w.tribes[0].records = 1.0;
        w.tribes[1].records = 1.0;
        w.shift_relation(w.tribes[0].id, id, 0.8);
        for (person, parent, sex) in [(x, m[0], Sex::Female), (y, chief, Sex::Male)] {
            let s = w.sim_mut(person);
            s.partner = None;
            s.age = 300;
            s.sex = sex;
            s.father = Some(parent);
            s.mother = None;
            w.sim_mut(parent).children.push(person);
        }
        play(&mut w, m[0]);
        (w, x, y, id)
    }

    #[test]
    fn foreign_offers_wait_for_an_answer() {
        let (mut w, x, y, t) = neighbours();
        let us = w.tribes[0].id;
        assert!(check(&w, Peace(t)).unwrap().odds.is_some());
        assert!(check(&w, Match(t, x, y)).unwrap().odds.is_some());
        assert!(foreign_offer(&mut w, 1, 0, None));
        assert!(foreign_offer(&mut w, 1, 0, Some((y, x))));
        w.month += 1;
        month(&mut w);
        assert!(w.living.as_ref().unwrap().calls && w.treaties.is_empty() && w.sim(x).partner.is_none());
        let dice = (w.letters_rng.clone(), w.statecraft_rng.clone(), w.rng.clone());
        do_now(&mut w, Peace(t));
        assert!(crate::letters::sworn(&w, us, t).is_some());
        do_now(&mut w, Breach(t));
        assert!(w.treaties.is_empty() && w.stats.letters.broken == 1);
        do_now(&mut w, Match(t, x, y));
        assert_eq!(w.sim(x).partner, Some(y));
        assert!(w.tribes[1].members.contains(&x) && crate::statecraft::wed(&w, us, t));
        assert!(w.living.as_ref().unwrap().tidings.iter().any(|e| e.2.contains("went to live")));
        assert!(dice == (w.letters_rng.clone(), w.statecraft_rng.clone(), w.rng.clone()));
    }

    #[test]
    fn an_offer_gets_a_year_of_chances_and_one_answer_a_year() {
        let (mut w, _, _, t) = neighbours();
        let month_by_month = crate::letters::peace_odds(&w, w.tribes[0].id, t).unwrap();
        let odds = check(&w, Peace(t)).unwrap().odds.unwrap();
        assert!((odds - (1.0 - (1.0 - month_by_month).powi(12))).abs() < 1e-9);
        do_now(&mut w, Peace(t));
        if w.treaties.is_empty() {
            for _ in 0..11 {
                w.month += 1;
                month(&mut w);
                assert!(check(&w, Peace(t)).is_err_and(|e| e.contains("Ask again")));
            }
            foreign_offer(&mut w, 0, 1, None);
            month(&mut w);
            assert!(check(&w, Peace(t)).is_ok(), "they may still ask you");
        }
    }

    #[test]
    fn either_offer_can_be_refused_and_children_cannot_marry() {
        let (mut w, x, y, t) = neighbours();
        foreign_offer(&mut w, 0, 1, None);
        foreign_offer(&mut w, 0, 1, Some((x, y)));
        w.month += 1;
        month(&mut w);
        do_now(&mut w, Decline(t, true));
        do_now(&mut w, Decline(t, false));
        assert!(w.treaties.is_empty() && w.sim(x).partner.is_none());
        month(&mut w);
        w.sim_mut(x).age = ages::ADULT - 1;
        assert!(check(&w, Match(t, x, y)).is_err());
    }

    #[test]
    fn a_demand_for_tribute_waits_for_whoever_is_played() {
        let (mut w, _, _, t) = neighbours();
        w.cfg.tributaries = true;
        let us = w.tribes[0].id;
        let ruler = w.tribes[1].chief.unwrap();
        assert!(!demanded(&mut w, 0, 1), "nobody waits for a ruler who isn't played");
        assert!(check(&w, Submit(t)).is_err());
        assert!(demanded(&mut w, 1, 0));
        w.submission.waiting.push(crate::submission::Demand { by: t, on: us, ruler });
        w.month += 1;
        month(&mut w);
        assert!(w.living.as_ref().unwrap().calls && w.tribes[0].pays_to.is_none());
        do_now(&mut w, Submit(t));
        assert!(w.tribes[0].pays_to.is_some_and(|p| p.to == t) && w.submission.waiting.is_empty());
        assert!(check(&w, Submit(t)).is_err());
    }

    #[test]
    fn tribute_can_end_by_leave_or_in_defiance() {
        let (mut w, _, _, t) = neighbours();
        let us = w.tribes[0].id;
        let bond = |to| Some(crate::tribute::Bond { to, since: 0, paid: 0.0 });
        w.tribes[1].pays_to = bond(us);
        do_now(&mut w, Free(t));
        assert!(w.tribes[1].pays_to.is_none());
        w.tribes[0].pays_to = bond(t);
        let before = w.relation(us, t);
        do_now(&mut w, Defy(t));
        assert!(w.tribes[0].pays_to.is_none() && w.relation(us, t) < before);
    }

    fn seat_taken() -> (World, Vec<SimId>) {
        let (mut w, m) = village();
        w.tribes[0].chiefdom = true;
        w.tribes[0].chief = Some(m[0]);
        w.tribes[0].last_chief = Some(m[0]);
        w.sim_mut(m[1]).patron = Some(m[0]);
        (w, m)
    }

    fn ruler() -> (World, Vec<SimId>) {
        let (mut w, m) = seat_taken();
        play(&mut w, m[0]);
        (w, m)
    }

    #[test]
    fn a_wish_outlives_the_ruler_but_cannot_give_away_the_estate() {
        let (mut w, m) = ruler();
        let (chief, heir, kin) = (m[0], m[1], m[2]);
        w.sim_mut(kin).mother = Some(chief);
        w.sim_mut(chief).children.push(kin);
        w.sim_mut(kin).age = ages::ADULT - 1;
        update(&mut w, false);
        assert!(check(&w, Heir(Some(kin))).is_err());
        w.sim_mut(kin).age += 1;
        w.tribes[0].state.regime = crate::statecraft::Regime::Kingship;
        update(&mut w, false);
        assert!(check(&w, Heir(Some(kin))).is_err_and(|s| s.contains("custom")));
        w.tribes[0].state.regime = crate::statecraft::Regime::Chiefs;
        update(&mut w, false);
        do_now(&mut w, Heir(Some(kin)));
        do_now(&mut w, Heir(None));
        assert_eq!(w.tribes[0].wish, None);
        do_now(&mut w, Heir(Some(kin)));
        w.activate(0);
        w.kill(chief, DeathCause::OldAge);
        life::handle_deaths(&mut w);
        w.living = None;
        assert_eq!(w.tribe.seat_heir, Some(heir));
        assert_eq!(crate::heirs::wish(&w, chief, &[heir, kin]), Some(kin));
        assert_eq!(crate::heirs::wish(&w, chief, &[heir]), Some(heir));
    }

    #[test]
    fn a_rulers_orders_can_be_read_back_and_lived_again() {
        let (mut w, m) = ruler();
        for d in [Share(Policy::KinFirst), Dues(5), Tribute(15), Heir(Some(m[1])), Heir(None)] {
            do_now(&mut w, d);
        }
        let story: String = w.god.commands().iter().map(|c| format!("{c}\n")).collect();
        let (mut again, _) = seat_taken();
        for d in [Call, Face(m[2]), Ignore(m[2]), BuyOff(m[2])] {
            let c: Command = format!("m0 do {d}").parse().unwrap();
            assert!(matches!(c.act, Act::Do(read) if read == d));
        }
        god::ordain(&mut again, &god::read(&story).unwrap());
        for _ in 0..12 { w.step(); again.step(); }
        assert_eq!(w.fingerprint(), again.fingerprint());
        assert_eq!(shown(&w), shown(&again));
    }

    #[test]
    fn the_fields_wait_for_a_call_and_the_roll_is_true() {
        let (mut w, m) = ruler();
        let cell = w.tribes[0].cells[0];
        w.land.river_edge[cell] = 1;
        w.land.plots[cell] = 500;
        crate::earthworks::untouched(&mut w.land);
        for &x in &m {
            let s = w.sim_mut(x);
            s.sex = Sex::Male;
            s.knows |= tech::with(&[Tech::Irrigation]);
            s.fields = vec![farm::Field { cell, plots: 2, sown: None, growth: 0.0, seed: 1.0, density: 1.0, manure: 0.0, soil: None, titled: false, fallow: 0, sow_again: None, kind: Default::default() }];
        }
        while !farm::rests(&w, &w.tribes[0].cells) { w.month += 1; }
        let dice = w.corvee_rng.clone();
        w.activate(0);
        crate::corvee::month(&mut w);
        w.activate(0);
        assert_eq!(w.stats.corvee.calls, 0);
        update(&mut w, false);
        let offer = check(&w, Call).unwrap();
        assert!(offer.says.contains("ditches") && offer.says.contains("3 months"));
        do_now(&mut w, Call);
        assert!(offer.says.contains(&format!("{} men", w.stats.corvee.called)), "{}", offer.says);
        assert!(check(&w, Call).is_err() && w.corvee_rng == dice);
        for _ in 0..3 {
            w.activate(0);
            crate::corvee::month(&mut w);
            w.activate(0);
            w.month += 1;
        }
        assert_eq!(w.stats.corvee.months, 3.0 * w.stats.corvee.called as f64);
        assert!(w.corvee.duties.is_empty());
    }

    #[test]
    fn a_defiant_head_waits_for_the_rulers_answer() {
        for answer in 0..3 {
            let (mut w, m) = ruler();
            let (c, h) = (m[0], m[2]);
            for &x in &m[3..12] { w.sim_mut(x).patron = Some(c); }
            w.sim_mut(h).grievance = 10.0;
            let dice = (w.rng.clone(), w.warband_rng.clone());
            w.activate(0);
            let f = social::Factions::build(&mut w);
            assert!(!politics::tribute_stage(&mut w, &f));
            f.release(&mut w);
            w.activate(0);
            w.month += 1;
            month(&mut w);
            assert!(w.sim(h).pays < 0.5 && w.sim(h).grievance == 10.0);
            assert!(check(&w, Face(h)).unwrap().odds.is_some());
            assert!(dice == (w.rng.clone(), w.warband_rng.clone()));
            do_now(&mut w, [Ignore(h), BuyOff(h), Face(h)][answer]);
            assert!(check(&w, Face(h)).is_err());
            match answer {
                0 => assert_eq!(w.sim(h).grievance, 10.0),
                1 => assert_eq!((w.sim(h).grievance, w.sim(c).store), (5.0, 11.0)),
                _ => assert_eq!(w.stats.defiant_beaten + w.stats.defiant_won, 1),
            }
            assert!(dice == (w.rng.clone(), w.warband_rng.clone()));
        }
    }

    #[test]
    fn the_rulers_example_waits_on_custom_and_promises() {
        let (mut w, _) = ruler();
        let custom = w.tribes[0].sharing;
        do_now(&mut w, Share(Policy::Need));
        w.activate(0);
        politics::sharing_policy(&mut w);
        assert_eq!((w.tribe.policy, w.tribe.sharing), (Policy::Need, custom));
        w.tribe.concession_until = 2;
        politics::sharing_policy(&mut w);
        assert_eq!(w.tribe.policy, Policy::Equal);
        w.activate(0);
        assert!(check(&w, Share(Policy::Merit)).is_err());
        w.month = 2;
        w.cfg.forced_policy = Some(Policy::KinFirst);
        assert!(check(&w, Share(Policy::Need)).is_err());
        w.cfg.forced_policy = None;
        w.activate(0);
        politics::sharing_policy(&mut w);
        assert_eq!(w.tribe.policy, Policy::Need);
    }

    #[test]
    fn asking_more_does_not_of_itself_change_willingness() {
        let (mut w, m) = ruler();
        let before = (w.rng.clone(), w.household_rng.clone(), rule::orders(&w, m[0]).unwrap().holds);
        do_now(&mut w, Dues(0));
        assert_eq!(politics::tribute_rate(&w, m[0]), 0.0);
        do_now(&mut w, Dues(30));
        do_now(&mut w, Tribute(10));
        assert_eq!(politics::tribute_rate(&w, m[0]), politics::MAX_TRIBUTE);
        assert_eq!(crate::tribute::share(&w, m[0]), 0.1);
        assert!(check(&w, Dues(31)).is_err() && check(&w, Tribute(30)).is_err());
        assert!(before == (w.rng.clone(), w.household_rng.clone(), rule::orders(&w, m[0]).unwrap().holds));
        assert_eq!(w.living.as_ref().unwrap().spent, 0);
    }

    #[test]
    fn with_no_orders_the_rulers_nature_still_decides() {
        let (mut w, m) = ruler();
        let rates = |w: &World| (politics::tribute_rate(w, m[0]), crate::tribute::share(w, m[0]));
        let before = rates(&w);
        w.activate(0);
        politics::sharing_policy(&mut w);
        let way = w.tribe.policy;
        w.living = None;
        politics::sharing_policy(&mut w);
        assert_eq!((rates(&w), w.tribe.policy), (before, way));
        w.activate(0);
        play(&mut w, m[2]);
        assert!(check(&w, Dues(0)).is_err() && !json(&w).contains("Your rule"));
    }

    #[test]
    fn hear_who_left_and_where_the_food_went() {
        let (mut w, m) = village();
        let (id, follower, rival) = (m[0], m[1], m[2]);
        w.sim_mut(follower).patron = Some(id);
        play(&mut w, id);
        w.sim_mut(follower).patron = Some(rival);
        robbed(&mut w, id);
        robbed(&mut w, id);
        w.activate(0);
        let cell = w.sim(id).camp;
        assert!(crate::granary::open(&mut w, cell, &[id], true, true));
        crate::granary::deposit(&mut w, cell, id, 8.0);
        w.activate(0);
        w.month += 1;
        month(&mut w);
        let news = &w.living.as_ref().unwrap().tidings;
        assert!(news.iter().any(|e| e.2.contains(&format!("{} now follows {}", person(follower), person(rival)))));
        assert!(news.iter().any(|e| e.2.contains("8.0 went to the common granary")));
        assert_eq!(news.iter().filter(|e| e.2.contains("Someone stole")).count(), 1);
        w.sim_mut(id).store -= 0.5;
        w.month += 1;
        month(&mut w);
        assert_eq!(w.living.as_ref().unwrap().tidings.iter().filter(|e| e.2.contains("Household food")).count(), 1);
    }

    #[test]
    fn coming_of_age_can_mean_an_empty_store_of_your_own() {
        let (mut w, m) = village();
        let id = m[0];
        w.sim_mut(id).age = ages::ADULT - 1;
        w.sim_mut(id).mother = Some(m[1]);
        w.sim_mut(id).store = 0.0;
        play(&mut w, id);
        w.sim_mut(id).age += 1;
        w.month += 1;
        month(&mut w);
        assert!(json(&w).contains("keep your own store"));
    }

    #[test]
    fn far_peoples_count_but_cannot_be_asked_for_tribute() {
        let (mut w, m) = village();
        w.tribes[1].cells.clear();
        w.tribes[0].cells.clear();
        w.tribes[0].chief = Some(m[0]);
        play(&mut w, m[0]);
        assert!(json(&w).contains(r#"free · out of reach","pays":false,"deeds":[]"#));
        w.tribes[1].pays_to = Some(crate::tribute::Bond { to: w.tribes[0].id, since: 0, paid: 0.0 });
        assert!(json(&w).contains(r#"pay you · out of reach","pays":true,"deeds":[]"#));
        assert!(rules_all(&w, w.sim(m[0]), false));
    }

    #[test]
    fn a_rest_keeps_its_reason_until_work_is_reckoned_again() {
        let (mut w, m) = village();
        play(&mut w, m[0]);
        w.sim_mut(m[0]).ill_until = w.month + 1;
        w.activate(0);
        life::set_labour(&mut w);
        w.activate(0);
        w.month += 1;
        assert!(check(&w, Train).is_err_and(|e| e.contains("ill")));
        w.sim_mut(m[0]).sits_out = false;
        w.sim_mut(m[0]).bound_until = w.month + 3;
        assert!(check(&w, Train).is_err_and(|e| e.contains("captive")));
    }

    #[test]
    fn coin_cannot_feed_guests_when_nobody_can_sell() {
        let (mut w, m) = village();
        for &x in &m { w.sim_mut(x).store = 0.0; }
        w.sim_mut(m[0]).coin = 200.0;
        play(&mut w, m[0]);
        let reason = now(&mut w, Act::Do(Feast)).unwrap();
        assert!(reason.contains("cannot buy"), "{reason}");
        assert_eq!(w.living.as_ref().unwrap().spent, 0);
        assert_eq!(w.stats.patronage.feasts, 0);
        w.sim_mut(m[0]).store = 200.0;
        do_now(&mut w, Feast);
        assert_eq!(w.stats.patronage.feasts, 1);
        assert_eq!(w.living.as_ref().unwrap().said, Some(format!("You fed {} guests", w.stats.patronage.guests)));
    }

    #[test]
    fn a_child_can_give_only_their_own_food() {
        let (mut w, m) = village();
        let (child, mother, friend) = (m[0], m[1], m[2]);
        w.sim_mut(child).age = ages::BIRTH + 13 * 12;
        w.sim_mut(child).mother = Some(mother);
        w.sim_mut(child).store = 0.0;
        play(&mut w, child);
        assert_eq!(household::owner(&w, child), mother);
        assert!(now(&mut w, Act::Do(Gift(friend, 1))).unwrap().contains("your own"));
        w.sim_mut(child).store = 1.0;
        do_now(&mut w, Gift(friend, 1));
        assert_eq!((w.sim(child).store, w.sim(mother).store), (0.0, 12.0));
    }

    #[test]
    fn another_of_the_chiefs_followers_can_side_with_you() {
        let mut joined = 0;
        for seed in 0..20 {
            let (mut w, m) = village();
            w.tribes[0].chief = Some(m[0]);
            for &x in &m[1..6] { w.sim_mut(x).patron = Some(m[0]); }
            w.rng = ChaCha8Rng::seed_from_u64(seed);
            w.activate(0);
            let f = social::Factions::build(&mut w);
            let result = politics::contest(&mut w, &f, f.pos_of(m[0]).unwrap(), f.pos_of(m[1]).unwrap());
            joined += usize::from(!result.rebels.is_empty());
            f.release(&mut w);
        }
        assert!(joined > 0 && joined < 20);
        let (mut w, m) = village();
        w.tribes[0].chief = Some(m[0]);
        for &x in &m[1..6] { w.sim_mut(x).patron = Some(m[0]); }
        play(&mut w, m[1]);
        let says = check(&w, Seat).unwrap().says;
        assert!(says.contains("patron") && says.contains("strength") && m[2..6].iter().any(|&x| says.contains(&w.sim(x).name)), "{says}");
    }

    #[test]
    fn weighing_a_challenge_touches_nobody() {
        let (mut w, m) = village();
        let (chief, id) = (m[0], m[1]);
        w.tribes[0].chief = Some(chief);
        w.sim_mut(m[2]).patron = Some(id);
        w.activate(0);
        let before = (w.fingerprint(), w.rng.clone(), w.warband_rng.clone(), w.disease_rng.clone(), w.chronicle.len(), w.stats.claims, w.stats.challenges);
        let odds = politics::odds_of_seat(&mut w, id).unwrap().chance;
        let after = (w.fingerprint(), w.rng.clone(), w.warband_rng.clone(), w.disease_rng.clone(), w.chronicle.len(), w.stats.claims, w.stats.challenges);
        assert!(before == after);
        w.activate(0);
        // It comes to about what happens when they really try.
        let won = (0..60).filter(|&seed| {
            let (mut w, m) = village();
            w.tribes[0].chief = Some(m[0]);
            w.sim_mut(m[2]).patron = Some(m[1]);
            w.rng = ChaCha8Rng::seed_from_u64(seed);
            w.activate(0);
            politics::go_for_seat(&mut w, m[1]).unwrap();
            w.tribe.chief == Some(m[1])
        }).count() as f64 / 60.0;
        assert!((won - odds).abs() < 0.25, "told {odds}, came to {won}");
    }

    #[test]
    fn weighing_a_challenge_breaks_no_oaths() {
        let sworn = |seed: u64| {
            let (mut w, m) = village();
            w.cfg.oaths = true;
            w.tribes[0].chief = Some(m[0]);
            for &x in &m[1..8] { w.sim_mut(x).patron = Some(m[0]); }
            for &x in &m[8..] { w.sim_mut(x).patron = Some(m[1]); }
            w.rng = ChaCha8Rng::seed_from_u64(seed);
            w.oaths_rng = ChaCha8Rng::seed_from_u64(seed);
            w.activate(0);
            for &x in &m { w.oaths.sworn.insert(x, (m[0], 0)); }
            w.oaths.sworn.remove(&m[0]);
            (w, m)
        };
        let (mut w, m) = sworn(1);
        let before = (w.fingerprint(), w.oaths.clone(), w.stats.oaths, w.oaths_rng.clone(), w.rng.clone());
        let odds = politics::odds_of_seat(&mut w, m[1]).unwrap().chance;
        let after = (w.fingerprint(), w.oaths.clone(), w.stats.oaths, w.oaths_rng.clone(), w.rng.clone());
        assert!(before == after);
        // It comes to about what happens when they really try, and then oaths are kept and broken.
        let (mut won, mut kept, mut broken) = (0, 0, 0);
        for seed in 0..100 {
            let (mut w, m) = sworn(seed);
            politics::go_for_seat(&mut w, m[1]).unwrap();
            won += u32::from(w.tribe.chief == Some(m[1]));
            kept += w.stats.oaths.kept;
            broken += w.stats.oaths.broken - w.stats.oaths.forsworn_claims;
        }
        assert!((won as f64 / 100.0 - odds).abs() < 0.2, "told {odds}, came to {won} in 100");
        assert!(kept > 0 && broken > 0, "{kept} {broken}");
        let (mut w, m) = sworn(1);
        w.activate(0);
        play(&mut w, m[1]);
        assert!(check(&w, Seat).unwrap().says.contains("breaks your oath"));
    }

    #[test]
    fn goods_can_be_bought_from_the_next_camp() {
        let (mut w, m) = village();
        let here = w.sim(m[0]).camp;
        let cells = w.tribes[0].cells.clone();
        let Some(&next) = cells.iter().find(|&&c| c != here && camp::steps_to(&w, m[0], c) == 1) else { panic!("one camp only") };
        w.sim_mut(m[1]).camp = next;
        play(&mut w, m[0]);
        let had = w.sim(m[0]).goods[Artifact::Bow as usize];
        do_now(&mut w, Buy(m[1], Ware::Goods(Artifact::Bow)));
        assert_eq!(w.sim(m[0]).goods[Artifact::Bow as usize], had + 1);
    }

    #[test]
    fn a_chief_everybody_pays_is_an_emperor() {
        let mut asked = [0; 2];
        for seed in 0..30 {
            let (mut w, m) = village();
            let id = m[0];
            w.cfg.tributaries = true;
            w.living_rng = ChaCha8Rng::seed_from_u64(seed);
            w.tribes[0].chief = Some(id);
            let them = w.tribes[1].id;
            let weak = w.tribes[1].members.clone();
            let mut band = w.tribes[1].clone();
            (band.id, band.outcast, band.members) = (90, Some(crate::outcasts::Outcast { from: them, judge: None }), vec![weak[0]]);
            w.tribes.push(band);
            for &x in &weak[6..] { w.sim_mut(x).beaten_until = 90; }
            play(&mut w, id);
            assert!(!json(&w).contains("emperor") && !json(&w).contains("empress"));
            if check(&w, Demand(them)).is_err_and(|e| e.contains("far")) {
                w.sim_mut(id).tribe = w.tribes[0].id;
                let cell = w.tribes[0].cells[0];
                let next = w.land.neighbours(cell)[0];
                w.tribes[1].cells.push(next);
                w.land.owner[next] = them;
                now(&mut w, Act::Do(Work(Work::Usual)));
            }
            w.living.as_mut().unwrap().strength = 900.0;
            do_now(&mut w, Demand(them));
            let pays = w.tribes[1].pays_to.is_some_and(|p| p.to == w.tribes[0].id);
            asked[pays as usize] += 1;
            assert_eq!(w.living.as_ref().unwrap().aims[12], pays);
            assert_eq!(json(&w).contains("emperor") || json(&w).contains("empress"), pays);
            if pays { assert!(now(&mut w, Act::Do(Demand(them))).is_some(), "they pay already"); }
        }
        assert!(asked[1] > 0, "{asked:?}");
    }

    #[test]
    fn a_life_can_be_lived_in_greece() {
        let start = crate::starts::nth(1).unwrap();
        let mut w = World::new(start.settle(Config { starting_population: start.founders(), ..Config::default() }), 3);
        w.step();
        let names = Names::of(&w, std::iter::empty());
        assert_eq!(lives(&w, &names).matches("\"id\":").count(), 6);
        let id = w.tribes[0].members.iter().copied().find(|&x| w.sim(x).alive && w.sim(x).is_adult()).unwrap();
        play(&mut w, id);
        do_now(&mut w, Hone(0));
        assert!(json(&w).contains("\"life\":{"));
    }

    #[test]
    fn there_is_somebody_to_be_from_the_first_month() {
        let mut w = World::new(small(), 3);
        for _ in 0..15 {
            let names = Names::of(&w, std::iter::empty());
            assert!(lives(&w, &names).matches("\"id\":").count() >= 3, "nobody to be in month {}", w.month);
            for _ in 0..12 { w.step(); }
        }
    }

    fn on_the_road(foreign: bool) -> (World, SimId, SimId, usize) {
        let (mut w, m) = village();
        let id = m[0];
        let from = w.sim(id).camp;
        let c = w.land.neighbours(from).iter().copied().find(|&c| !w.land.is_sea(c)).unwrap();
        let t = usize::from(foreign);
        let x = w.tribes[t].members[1];
        for tribe in w.tribes.iter_mut() { tribe.cells.retain(|&cell| cell != c); }
        w.tribes[t].cells.push(c);
        w.land.owner[c] = w.tribes[t].id;
        let s = w.sim_mut(x);
        s.age = 260;
        s.camp = c;
        s.store = 8.0;
        s.knows |= tech::with(&[Tech::Bow, Tech::Coinage]);
        s.goods[Artifact::Bow as usize] = 2;
        play(&mut w, id);
        (w, id, x, c)
    }

    #[test]
    fn a_walk_home_is_already_paid_for() {
        for foreign in [false, true] {
            let (mut w, id, x, c) = on_the_road(foreign);
            let home = w.sim(id).camp;
            let other = w.tribes[0].members[2];
            let days = visit::days(&w, Visit(c));
            assert!(days >= 2 && scene(&w).contains(&format!("do visit {c}")));
            assert!(check(&w, Return).is_err());
            let mut dice = w.rng.clone();
            do_now(&mut w, Visit(c));
            assert_eq!(w.sim(id).camp, home);
            assert_eq!(w.living.as_ref().unwrap().spent, days);
            assert!(scene(&w).contains(&format!(r#""cell":{c},"own":false,"ours":{}"#, !foreign)));
            assert!(scene(&w).contains("do return"));
            assert!(meet(&w, x).contains(&format!("do challenge {x}")));
            assert_eq!(meet(&w, other), "null");
            for d in [Build, Pray(0), Talk(other), Visit(c)] { assert!(check(&w, d).is_err()); }
            if foreign { assert!(check(&w, Wed(x)).unwrap_err().contains("another people")); }
            do_now(&mut w, Talk(x));
            do_now(&mut w, Buy(x, Ware::Goods(Artifact::Bow)));
            assert_eq!(w.sim(id).goods[Artifact::Bow as usize], 1);
            w.sim_mut(x).goods[Artifact::Bow as usize] = 0;
            do_now(&mut w, Gift(x, 1));
            do_now(&mut w, Sell(x, Ware::Goods(Artifact::Bow)));
            do_now(&mut w, Challenge(x));
            assert!(check(&w, Return).is_err());
            do_now(&mut w, Yield);
            assert_eq!(w.stats.attacks_abroad, u32::from(foreign));
            let spent = w.living.as_ref().unwrap().spent;
            do_now(&mut w, Return);
            assert_eq!(w.living.as_ref().unwrap().spent, spent);
            assert_eq!(dice.r#gen::<u64>(), w.rng.clone().r#gen::<u64>());
            assert_eq!(meet(&w, x), "null");
        }
    }

    #[test]
    fn outcasts_are_found_on_land_others_hold() {
        let (mut w, _, _, c) = on_the_road(true);
        w.tribes[0].cells.push(c);
        w.tribes[1].outcast = Some(crate::outcasts::Outcast { from: w.tribes[0].id, judge: None });
        w.tribes[1].name.clear();
        assert_eq!(visit::host(&w, c), Some(1));
        assert!(check(&w, Visit(c)).is_ok());
        assert_eq!(scene(&w).matches(&format!(r#"{{"cell":{c},"#)).count(), 1);
        assert!(scene(&w).contains(r#""people":"outcasts""#));
    }

    #[test]
    fn a_visit_ends_with_the_month_and_replays() {
        let (mut w, id, x, c) = on_the_road(true);
        let (mut again, _, _, _) = on_the_road(true);
        let from = w.sim(id).camp;
        for d in [Visit(c), Talk(x), Fight(x)] { do_now(&mut w, d); }
        let story: String = w.god.commands().iter().skip(1).map(|c| format!("{c}\n")).collect();
        god::ordain(&mut again, &god::read(&story).unwrap());
        god::between(&mut again);
        assert_eq!(scene(&w), scene(&again));
        assert_eq!(w.sim(id).camp, from);
        assert_eq!(w.stats.attacks_abroad, 1);
        w.step();
        again.step();
        assert!(w.living.as_ref().unwrap().away.is_none());
        assert_eq!(w.fingerprint(), again.fingerprint());
    }

    #[test]
    fn not_everybody_can_take_the_road() {
        let (mut w, id, _, c) = on_the_road(true);
        let (a, b) = (w.tribes[0].id, w.tribes[1].id);
        w.shift_relation(a, b, -1.0);
        assert!(check(&w, Visit(c)).unwrap().says.contains("dangerous"));
        assert!(check(&w, Visit(usize::MAX)).is_err());
        w.sim_mut(id).age = 20;
        assert!(check(&w, Visit(c)).is_err());
        w.sim_mut(id).age = 260;
        w.sim_mut(id).bound_until = 5;
        assert!(check(&w, Visit(c)).is_err());
        w.sim_mut(id).bound_until = 0;
        w.sim_mut(id).ill_until = 5;
        assert!(check(&w, Visit(c)).is_err());
        w.sim_mut(id).ill_until = 0;
        w.living.as_mut().unwrap().spent = DAYS - 1;
        assert!(check(&w, Visit(c)).is_err() && scene(&w).contains("too few days"));
    }

    #[test]
    fn a_bout_is_one_day_and_can_be_lived_again() {
        let (mut w, m) = world();
        let (a, x) = (m[0], m[1]);
        play(&mut w, a);
        let mut dice = w.rng.clone();
        assert!(check(&w, Strike).is_err());
        do_now(&mut w, Challenge(x));
        assert!(check(&w, Talk(x)).is_err() && check(&w, Spare).is_err());
        let told = w.living.as_ref().unwrap().tidings.len();
        do_now(&mut w, Guard);
        assert_eq!(w.living.as_ref().unwrap().tidings.len(), told);
        let seen = scene(&w);
        assert_eq!(seen, scene(&w));
        assert!(seen.contains(r#""round":1"#));
        do_now(&mut w, Yield);
        assert!(w.sim(a).beaten_until > w.month && scene(&w).contains(r#""done":"lost""#));
        assert_eq!(w.living.as_ref().unwrap().spent, 1);
        assert_eq!(dice.r#gen::<u64>(), w.rng.clone().r#gen::<u64>());
        let (mut again, _) = world();
        let story: String = w.god.commands().iter().map(|c| format!("{c}\n")).collect();
        god::ordain(&mut again, &god::read(&story).unwrap());
        god::between(&mut again);
        assert_eq!(scene(&again), scene(&w));
        do_now(&mut w, Work(Work::Hard));
        assert!(w.living.as_ref().unwrap().bout.is_none());
        do_now(&mut again, Work(Work::Hard));
        w.step();
        again.step();
        assert_eq!(w.fingerprint(), again.fingerprint());
    }

    #[test]
    fn a_fight_ends_at_nightfall_or_when_somebody_is_gone() {
        let (mut w, m) = world();
        play(&mut w, m[0]);
        do_now(&mut w, Challenge(m[1]));
        w.kill(m[1], DeathCause::Struck);
        assert!(w.living.as_ref().unwrap().bout.is_none());
        do_now(&mut w, Challenge(m[2]));
        play(&mut w, m[3]);
        assert!(w.living.as_ref().unwrap().bout.is_none());
        do_now(&mut w, Challenge(m[0]));
        w.step();
        assert!(w.living.as_ref().unwrap().bout.is_none());
        assert!(w.sim(m[3]).beaten_until > w.month);
    }

    #[test]
    fn the_winner_can_spare_or_kill() {
        for end in [Spare, Kill] {
            let (mut w, m) = world();
            play(&mut w, m[0]);
            do_now(&mut w, Challenge(m[1]));
            for _ in 0..10 {
                if check(&w, Strike).is_err() { break; }
                do_now(&mut w, Strike);
            }
            assert!(check(&w, Guard).is_err());
            do_now(&mut w, end);
            assert_eq!(w.sim(m[1]).alive, end == Spare);
            if end == Kill { assert_eq!(w.sim(m[1]).death, Some(DeathCause::Violence)); }
            assert!(scene(&w).contains(r#""done":"won""#));
        }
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
            for d in [Pray(w.sim(id).faith), Give(w.sim(id).faith), Clear, Sow, Build, Make(Artifact::Bow)] {
                if check(&w, d).is_ok() { do_now(&mut w, d); }
            }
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
        // A life may end before five years are out. Check every month, including
        // the last, and go on until we have watched the same person for all sixty.
        for seed in 3..13 {
            let mut w = World::new(small(), seed);
            let id = w.tribe_population(&w.tribes[0]).find(|s| !s.is_female()).unwrap().id;
            play(&mut w, id);
            for _ in 0..60 {
                if check(&w, Sow).is_ok() { do_now(&mut w, Sow); }
                w.step();
                let s = w.sim(id);
                assert_eq!((s.partner, s.thefts, s.attacks), (None, 0, 0));
                assert!(!w.chronicle.iter().any(|e| e.text.starts_with(&format!("{} challenged", person(id)))));
                if !s.alive { break; }
            }
            if w.month == 60 { return; }
        }
        panic!("no life lasted five years");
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
    fn only_a_march_costs_the_sworn_their_word() {
        let (mut w, m) = world();
        let (chief, id) = (m[0], m[1]);
        w.tribes[0].chief = Some(chief);
        play(&mut w, id);
        assert!(check(&w, RefuseMarch).is_err());
        do_now(&mut w, Swear);
        offered(&w, RefuseMarch);
        do_now(&mut w, RefuseMarch);
        assert!(check(&w, RefuseMarch).is_err());
        offered(&w, March);
        do_now(&mut w, March);
        let mut party = vec![chief, id];
        assert_eq!(fall_out(&mut w, 0, &mut party), None);
        w.activate(0);
        warbands::form(&mut w, chief, &m[1..5]);
        w.activate(0);
        do_now(&mut w, RefuseMarch);
        assert_eq!(fall_out(&mut w, 0, &mut vec![chief]), None);
        assert_eq!(w.stats.oaths.broken, 0);
        assert_eq!(fall_out(&mut w, 0, &mut party), Some(id));
        assert_eq!(party, [chief]);
        assert_eq!(w.stats.oaths.broken, 1);
        assert!(warbands::of(&w, id).is_none());
        assert!(check(&w, March).is_err());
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
    fn ruler_orders_need_the_seat_and_their_own_customs() {
        let (mut w, m) = world();
        w.tribes[0].chief = Some(m[0]);
        for id in [m[1], m[0]] {
            if id == m[0] {
                w.cfg.standing_armies = false;
                w.cfg.mercenaries = false;
                w.cfg.price_fixing = false;
                w.cfg.belief = false;
            }
            play(&mut w, id);
            let view = shown(&w);
            for d in [RaiseArmy, Disband, Hire, CancelHire, Company, Cap, Lift, Persecute, Tolerate].into_iter().chain(TEMPLE) {
                assert!(!view.contains(&format!(r#""act":"do {d}""#)));
                assert!(check(&w, d).is_err());
            }
        }
    }

    #[test]
    fn orders_do_not_outlive_the_person_played() {
        let (mut w, m) = world();
        play(&mut w, m[0]);
        for dead in [false, true] {
            let l = w.living.as_mut().unwrap();
            l.ballot = Ballot { stand: true, war: Some(true) };
            l.withhold = true;
            l.refuse_march = Some(m[2]);
            l.hire = Some(0);
            l.sailed = Some(w.month);
            if dead {
                w.kill(m[1], DeathCause::OldAge);
                settle(&mut w);
                month(&mut w);
            } else {
                play(&mut w, m[1]);
            }
            let l = w.living.as_ref().unwrap();
            assert!(!l.ballot.stand && l.ballot.war.is_none() && !l.withhold && l.sailed.is_none());
            assert!(l.refuse_march.is_none() && l.hire.is_none());
        }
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
            let (mut w, m) = village();
            play(&mut w, m[0]);
            w
        };
        let (w, _) = world();
        assert!(json(&w).starts_with(r#"{"life":null,"lives":["#));
        let w = start();
        let view = json(&w);
        let fields = "who name woman age tribe cell since line rows over before days most_days calls said body traits skills holds standing deeds people peoples gods places aims tidings away moments bout";
        assert_eq!(keys(view.split_once(r#""life":"#).unwrap().1), fields);
        assert_eq!(keys(view.split_once(r#""body":"#).unwrap().1), "hunger fed ill hurt with_child");
        assert_eq!(keys(view.split_once(r#""standing":"#).unwrap().1), "prestige rank of followers infamy title follows gang warband");
        assert_eq!(keys(view.split_once(r#""holds":"#).unwrap().1), "food lasts coin goods animals plots knows");
        assert_eq!(keys(view.split_once(r#""people":["#).unwrap().1), "id name woman age line is group regard cell deeds");
        assert_eq!(keys(view.split_once(r#""list":["#).unwrap().1), "act label days odds says no on");
        assert_eq!(keys(view.split_once(r#""gods":["#).unwrap().1), "id name says share deeds");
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
