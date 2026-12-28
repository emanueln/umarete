//! The camp somebody lives in, as they would find it on foot: who lives in which house, what each does
//! by day, and what they say when spoken to. The page draws it (see `walk.js`). All of this only looks:
//! no month passes, no die is rolled and nothing is changed, so a camp walked through every month has
//! the same history as one never visited.
use super::*;
use crate::land::Terrain;
use crate::specialists::Role;
use crate::vice::Trade;
use crate::violence::Cause;
use crate::{publicworks, urban};

/// Regard from which someone tells you whom they hate, and what they think of their ruler.
const TRUSTS: f32 = 0.35;
/// Age in years until which a child only plays, and from which people look back.
const PLAYS: u32 = 10;
const LOOKS_BACK: u32 = 40;
/// Months for which something is news, and after which it is a memory.
const NEWS: u32 = 24;
const MEMORY: u32 = 60;

/// Whoever is played, if they are alive and camp somewhere.
fn here(w: &World) -> Option<(&Living, &Sim, usize)> {
    let l = w.living.as_ref()?;
    let s = w.sim(l.who);
    (s.alive && s.camp < w.land.len()).then_some(())?;
    Some((l, s, match l.away { Some(c) => visit::host(w, c)?, None => home(w, s.id)? }))
}

/// What someone does with their day.
fn day(w: &World, s: &Sim) -> &'static str {
    let farms = |id: SimId| !w.sim(id).fields.is_empty();
    let head = household::hearth(w, s.id);
    if s.ill_until > w.month || s.sick.is_some() || s.beaten_until > w.month {
        return "bed";
    }
    if years(s) < PLAYS {
        return "play";
    }
    if w.houses.iter().any(|h| h.closed.is_none() && h.keeper == s.id && h.trade == Trade::Tavern) {
        return "tavern";
    }
    match s.role {
        Some(Role::Smith) => "forge",
        Some(Role::Priest) => "temple",
        Some(Role::Scribe) => "write",
        Some(Role::Fighter) => "guard",
        None if s.project.is_some() => "craft",
        None => match crate::diet::WAY_NAMES[s.way as usize] {
            "herders" => "herd",
            "farmers" => "field",
            _ if farms(head) => "field",
            _ => "wild",
        },
    }
}

/// A door is opened by somebody who lives behind it. Count what the
/// children have too, even when each keeps a store of their own.
fn inside(w: &World, l: &Living, names: &Names, head: SimId, family: &[&Sim], ours: bool) -> String {
    let me = w.sim(l.who);
    let kin = ours && family.iter().any(|s| s.id == me.id || social::close_kin(s, me));
    let open = kin || family.iter().any(|s| s.is_adult() && regard(w, l, s.id) >= 0.3);
    let why = (!open).then(|| text("Nobody here knows you well enough to let you in."));
    let food: f32 = family.iter().map(|s| s.store + s.grain).sum();
    let mut kinds: Vec<_> = Artifact::ALL.into_iter().filter_map(|a| {
        let n: u32 = family.iter().map(|s| s.goods[a as usize] as u32).sum();
        (n > 0).then_some((a, n))
    }).collect();
    kinds.sort_by_key(|&(_, n)| std::cmp::Reverse(n));
    let goods = list(kinds.into_iter().take(12), |(a, n)| format!("[{},{n}]", text(a.name())));
    format!(r#"{{"head":{},"open":{open},"why":{},"food":{food:.1},"goods":{goods}}}"#, called(names, w, head), or_null(why))
}

/// Who has a child too small to walk on them: their mother, or else a woman of the household, or whoever is there.
fn carrier(w: &World, folk: &[&Sim], b: &Sim) -> Option<SimId> {
    if years(b) >= 2 { return None; }
    if let Some(m) = folk.iter().find(|s| b.mother == Some(s.id)) { return Some(m.id); }
    let home = household::hearth(w, b.id);
    folk.iter().filter(|s| s.is_adult() && household::hearth(w, s.id) == home).min_by_key(|s| (!s.is_female(), s.id)).map(|s| s.id)
}

/// The camp of whoever is played, or nothing if they have none.
pub(crate) fn scene(w: &World) -> String {
    let Some((l, me, t)) = here(w) else { return "null".into() };
    let (c, tribe, land) = (l.away.unwrap_or(me.camp), &w.tribes[t], &w.land);
    let names = Names::of(w, std::iter::empty());
    let mut folk: Vec<&Sim> = w.tribe_population(tribe).filter(|s| s.alive && s.is_born() && s.camp == c).collect();
    folk.sort_unstable_by_key(|s| s.id);
    // On open plains there are no sides to speak of.
    let ground = w.cfg.terrain;
    let ashore: Vec<usize> = land.neighbours(c).iter().copied().filter(|&n| land.terrain[n] != Terrain::Sea).collect();
    let inland = ashore.iter().filter_map(|&n| land.side_between(c, n)).fold(0u8, |bits, i| bits | 1 << i);
    let sea = if ground { !inland & 0b11_1111 } else { 0 };
    let river = if ground { land.river_edge[c] } else { 0 };
    let ours = tribe.members.contains(&me.id);
    let mut families = BTreeMap::<SimId, Vec<&Sim>>::new();
    for &s in &folk { families.entry(household::hearth(w, s.id)).or_default().push(s); }
    let hearths = list(families, |(h, family)| {
        let room = inside(w, l, &names, h, &family, ours);
        let s = w.sim(h);
        let house = s.homes.iter().filter(|x| x.cell as usize == c).max_by(|a, b| (a.stands(), a.size).partial_cmp(&(b.stands(), b.size)).unwrap());
        let (make, size, done, state) = house.map_or((-1, 0.0, 0.0, 0.0), |x| (x.make as i32, x.size, x.done.min(1.0), x.state));
        let plots = list(s.fields.iter().filter(|f| f.cell == c), |f| format!("[{},{}]", f.plots, or_null(f.sown)));
        format!("[{h},{make},{size:.0},{done:.2},{state:.2},{plots},[{:.0},{:.0},{:.0}],{room}]", s.herd[0], s.herd[1], s.herd[2])
    });
    let people = list(&folk, |s| {
        let x = s.id;
        let mark = if x == me.id { "you" } else if l.suitors.contains(&x) { "asks" } else if l.last.family.contains(&x) { "kin" } else if bears(me, x) || bears(s, me.id) { "foe" } else { "" };
        format!(r#"{{"id":{x},"name":{},"called":{},"woman":{},"age":{},"hearth":{},"day":{},"mark":{},"chief":{},"on":{}}}"#,
            called(&names, w, x), text(&s.name), s.is_female(), years(s), household::hearth(w, x), text(day(w, s)), text(mark), tribe.chief == Some(x), or_null(carrier(w, &folk, s)))
    });
    let taverns = list(w.houses.iter().filter(|h| h.closed.is_none() && h.trade == Trade::Tavern && h.cell == c), |h| h.keeper.to_string());
    let works = list(w.public_works.all.iter().filter(|x| x.cell == c && publicworks::on(w)), |x| format!("[{},{:.0},{}]", x.kind as u8, 100.0 * x.state, x.done.is_some()));
    let shrine = land.monument[c].as_ref().map(|m| format!(r#"{{"god":{},"raised":{}}}"#, text(&petitioner::god_named(w, m.faith)), m.raised));
    let own = l.away.is_none();
    format!(r#"{{"cell":{c},"own":{own},"ours":{ours},"people_name":{},"roads":{},"tribe":{},"month":{},"who":{},"terrain":{},"era":{},"tier":{},"wall":{:.0},"sea":{sea},"river":{river},"hearths":{hearths},"people":{people},"taverns":{taverns},"works":{works},"shrine":{},"bout":{}}}"#,
        text(visit::called(tribe)), visit::roads(w, l, me), tribe.id, w.month, me.id, land.terrain[c] as u8, tribe.era as u8, urban::tier(w, c) as u8, 100.0 * camp::fort(w, c), or_null(shrine), or_null(l.bout.as_ref().map(|b| b.show(w, &names))))
}

/// One of several ways to say a thing, the same one all month.
fn one_of(w: &World, x: SimId, ways: &[&str]) -> String {
    ways[(x.wrapping_mul(31).wrapping_add(w.month.wrapping_mul(17)) as usize) % ways.len()].into()
}

/// What someone holds against someone, as they would say it to their face or behind their back.
fn wrong(cause: Cause, them: &str) -> String {
    match cause {
        Cause::Robbed => format!("{them} robbed me"),
        Cause::Rustled => format!("{them} took my animals"),
        Cause::Judged => format!("{them} did me an injustice"),
        Cause::Beaten => format!("{them} beat me"),
        Cause::Killed(who) => format!("{them} killed {}", person(who)),
        Cause::Attempt => format!("{them} tried to have me dead"),
        Cause::Carried(who) => format!("{them} carried off {}", person(who)),
        Cause::Cheated => format!("{them} cheated me at a game"),
        Cause::Unpaid => format!("{them} never paid me"),
        Cause::Usury => format!("{them} bled me over a loan"),
        Cause::Hoarded => format!("{them} kept back grain while we starved"),
        Cause::Dispossessed => format!("{them} took land that was mine"),
        Cause::Dismissed => format!("{them} took my command from me"),
        Cause::Bewitched => format!("{them} put a curse on me"),
        Cause::PassedOver => format!("{them} has the place at court that should be mine"),
        Cause::PutOut => format!("{them} put me out of office"),
        Cause::NoTriumph => format!("{them} would not give me my triumph"),
        _ => format!("{them} wronged me"),
    }
}

fn greeting(w: &World, l: &Living, s: &Sim, r: f32) -> String {
    let me = w.sim(l.who);
    if let Some(g) = s.grudges.iter().filter(|g| g.against == me.id).max_by(|a, b| a.weight.total_cmp(&b.weight)) {
        return format!("You have some nerve, coming to me. {}, and I have not forgotten it.", wrong(g.cause, "You"));
    }
    if l.suitors.contains(&s.id) {
        return "I hoped you would come. Have you thought about us?".into();
    }
    if !s.is_adult() {
        return one_of(w, s.id, &["Hello! Do you want to see what I found?", "I'm not doing anything!", "Are you coming to play?"]);
    }
    if s.ill_until > w.month || s.sick.is_some() {
        return "Don't come too near. I am not well.".into();
    }
    if marriage::married(me, s.id) {
        return one_of(w, s.id, &["There you are. Sit with me a while.", "I was just thinking of you.", "Have you eaten?"]);
    }
    if r >= 0.6 { one_of(w, s.id, &["It is good to see you!", "Come, sit down, friend.", "I was hoping to run into you."]) }
    else if r >= 0.3 { one_of(w, s.id, &["Good day to you.", "Yes? What is it?", "Well met."]) }
    else { one_of(w, s.id, &["What do you want?", "I have work to do.", "Say it quickly."]) }
}

fn faring(w: &World, s: &Sim) -> String {
    let mut says: Vec<String> = Vec::new();
    let hunger = s.starvation / s.starvation_limit();
    if hunger >= 0.5 { says.push("I am starving. I don't know how long I can go on.".into()); }
    else if hunger > 0.05 { says.push("There is not enough to eat.".into()); }
    if s.ill_until > w.month || s.sick.is_some() { says.push("I am ill, and it won't leave me.".into()); }
    if s.beaten_until > w.month { says.push("I ache all over from the beating I took.".into()); }
    if s.carrying.is_some() { says.push("I am with child.".into()); }
    if s.is_bound(w.month) || s.bond.is_some() { says.push("I am not free. I work for another's gain.".into()); }
    if s.debt > 1.0 { says.push("I owe more than I like to say.".into()); }
    if says.is_empty() {
        let head = w.sim(household::hearth(w, s.id));
        says.push(if head.store + head.grain >= 6.0 { "Well enough. There is food put by." } else { "I get by. There is food for today." }.into());
    }
    says.join(" ")
}

fn kin(w: &World, s: &Sim) -> String {
    let mut says: Vec<String> = Vec::new();
    let gone = |x: SimId| w.sim(x).died;
    if let Some(x) = s.partner.filter(|&x| w.sim(x).alive) {
        says.push(format!("I am married to {}.", person(x)));
    }
    let young: Vec<SimId> = s.children.iter().copied().filter(|&x| w.sim(x).alive && w.sim(x).is_born()).collect();
    match young.len() {
        0 => {}
        1 => says.push(format!("{} is my only living child.", person(young[0]))),
        n => says.push(format!("I have {n} living children. {} is the eldest.", person(young.iter().copied().max_by_key(|&x| (w.sim(x).age, std::cmp::Reverse(x))).unwrap()))),
    }
    let lost = s.children.iter().copied().filter(|&x| !w.sim(x).alive && w.month.saturating_sub(gone(x)) < NEWS).max_by_key(|&x| (gone(x), x));
    if let Some(x) = lost { says.push(format!("We buried {} not long ago.", person(x))); }
    let (alive, dead): (Vec<_>, Vec<_>) = [s.mother, s.father].into_iter().flatten().partition(|&x| w.sim(x).alive);
    if !alive.is_empty() { says.push(format!("{} still {}.", alive.iter().map(|&x| person(x)).collect::<Vec<_>>().join(" and "), if alive.len() == 1 { "lives" } else { "live" })); }
    else if let (true, Some(&x)) = (says.is_empty(), dead.first()) { says.push(format!("My parents are gone. I was {}'s child.", person(x))); }
    if says.is_empty() { "There is nobody left but me.".into() } else { says.join(" ") }
}

fn living_by(w: &World, s: &Sim) -> String {
    let work = match day(w, s) {
        "tavern" => "I keep the tavern.",
        "forge" => "I work metal.",
        "temple" => "I serve the gods.",
        "write" => "I keep the records.",
        "guard" => "I fight for those who feed me.",
        "herd" => "I follow the animals.",
        "field" => "I work the fields.",
        "play" => "I play! And I fetch water, when they catch me.",
        "bed" => "Nothing, until I am on my feet again.",
        "craft" => "I am busy making something.",
        _ => "I hunt and gather what the land gives.",
    };
    match s.patron.filter(|&x| w.sim(x).alive) {
        Some(x) if w.living.as_ref().is_some_and(|l| l.who == x) => format!("{work} And I follow you, as you know."),
        Some(x) => format!("{work} I follow {}.", person(x)),
        None if s.is_adult() => format!("{work} I follow nobody."),
        None => work.into(),
    }
}

/// What they think of whoever rules them.
fn ruler(w: &World, s: &Sim, chief: SimId, r: f32) -> String {
    if r < TRUSTS { return "I keep my thoughts about that to myself.".into(); }
    let grudge = s.grudges.iter().filter(|g| g.against == chief).max_by(|a, b| a.weight.total_cmp(&b.weight));
    let think = if let Some(g) = grudge { format!("{}. I will not forget it.", wrong(g.cause, &person(chief))) }
        else if s.grievance >= 0.5 { format!("{} takes and takes. It can't go on like this.", person(chief)) }
        else if s.grievance >= 0.15 { format!("There have been better rulers than {}.", person(chief)) }
        else if s.gratitude >= 0.3 { format!("{} has been good to us.", person(chief)) }
        else { format!("{} is no worse than another.", person(chief)) };
    if crate::oaths::bound_to(w, s.id, chief) { format!("{think} And I swore to them.") } else { think }
}

/// What people of a tribe talk about: what everybody there knows happened, `since` and `until` so many months ago.
fn told_of(w: &World, tribe: u32, since: u32, until: u32) -> impl Iterator<Item = &crate::world::ChronicleEvent> {
    let ago = move |m: u32| w.month.saturating_sub(m);
    w.chronicle.iter().rev().take_while(move |e| ago(e.month) <= since).filter(move |e| ago(e.month) >= until && e.tribe == tribe && e.rank >= 1 && e.kind != ChronicleKind::God)
}

fn topics(w: &World, l: &Living, s: &Sim, t: usize, r: f32) -> Vec<(&'static str, String)> {
    let me = l.who;
    let tribe = &w.tribes[t];
    let mut all = vec![("How are you?", faring(w, s)), ("What of your family?", kin(w, s)), ("How do you live?", living_by(w, s))];
    if years(s) < PLAYS { return all; }
    if let Some(c) = tribe.chief.filter(|&c| c != s.id && c != me) { all.push(("What do you think of our ruler?", ruler(w, s, c, r))); }
    if let Some(g) = s.grudges.iter().filter(|g| g.against != me).max_by(|a, b| a.weight.total_cmp(&b.weight)) {
        let alive = if w.sim(g.against).alive { "I have not forgotten it." } else { "They are dead now, and I am not sorry." };
        all.push(("Has anyone wronged you?", if r < TRUSTS { "That is my own business.".into() } else { format!("{}. {alive}", wrong(g.cause, &person(g.against))) }));
    }
    let fresh: Vec<_> = told_of(w, tribe.id, NEWS, 0).take(4).collect();
    let news = if fresh.is_empty() { "Nothing worth the telling.".into() } else {
        let e = fresh[(s.id as usize + w.month as usize) % fresh.len()];
        let when = match w.month.saturating_sub(e.month) { 0 | 1 => "Have you not heard?", 2..=11 => "This past year, now.", _ => "A year or two back." };
        format!("{when} {}.", e.text.trim_end_matches('.'))
    };
    all.push(("What news is there?", news));
    let god = pantheon::gods(s).filter(|g| g.0 != belief::NO_FAITH).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)));
    if w.cfg.belief {
        all.push(("Which gods do you keep?", god.map_or("None. What have the gods done for me?".into(), |g| format!("{}, above all.", petitioner::god_named(w, g.0)))));
    }
    if years(s) >= LOOKS_BACK {
        let grown = s.age.saturating_sub(ages::ADULT);
        if let Some(e) = told_of(w, tribe.id, grown, MEMORY).max_by_key(|e| (e.rank, e.month)) {
            all.push(("What do you remember of the old days?", format!("I was {} then. {}.", years(s).saturating_sub(w.month.saturating_sub(e.month) / 12), e.text.trim_end_matches('.'))));
        }
    }
    all
}

/// What somebody in the same camp says, and what can be done with them.
pub(crate) fn meet(w: &World, x: SimId) -> String {
    let Some((l, me, t)) = here(w) else { return "null".into() };
    if x == me.id || (x as usize) >= w.sims.len() || !w.tribes[t].members.contains(&x) || !w.sim(x).is_born() || !w.sim(x).alive || w.sim(x).camp != l.away.unwrap_or(me.camp) {
        return "null".into();
    }
    let names = Names::of(w, std::iter::empty());
    let (s, r) = (w.sim(x), regard(w, l, x));
    let relation = violence::relation(w, me.id, x).map(|what| text(&format!("your {}", what.split_once(' ').map_or("", |x| x.1))));
    let say = |s: &str| {
        // A sentence may begin with a name still to be filled in, so the capital comes last.
        let said = names.told(s, w.month, None);
        let mut c = said.chars();
        text(&c.next().map_or(String::new(), |a| a.to_uppercase().chain(c).collect()))
    };
    let topics = list(topics(w, l, s, t, r), |(ask, answer)| format!("[{},{}]", text(ask), say(&answer)));
    format!(r#"{{{},"is":{},"regard":{:.0},"greets":{},"topics":{topics},"deeds":{}}}"#,
        identity(w, &names, s), or_null(relation), 100.0 * r, say(&greeting(w, l, s, r)), offers(w, together(w, l, s)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::god;
    use crate::world::Config;

    fn lived() -> (World, SimId) {
        let mut w = World::new(Config { capacity: 75.0, grid: 6, across_km: 32.0, founding_tribes: 2, farming_tribes: 2, years: 60, ..Config::default() }, 3);
        while w.month < 24 { w.step(); }
        let who = w.population().filter(|s| s.alive && s.is_adult() && s.camp < w.land.len() && !s.is_bound(w.month)).map(|s| s.id).min().unwrap();
        let month = w.month;
        god::ordain(&mut w, &[god::Command { month, act: Act::Live(Some(who)) }]);
        god::between(&mut w);
        (w, who)
    }

    #[test]
    fn a_camp_shows_everyone_in_it_and_each_has_something_to_say() {
        let (w, who) = lived();
        let camp = w.sim(who).camp;
        let said = scene(&w);
        assert!(said.contains(&format!(r#""who":{who},"#)) && said.contains(r#""mark":"you""#));
        let t = home(&w, who).unwrap();
        let mut met = 0;
        for s in w.tribe_population(&w.tribes[t]).filter(|s| s.alive && s.is_born() && s.id != who) {
            let talk = meet(&w, s.id);
            assert_eq!(s.camp == camp, said.contains(&format!(r#"{{"id":{},"#, s.id)));
            assert_eq!(s.camp == camp, talk != "null", "only those in the same camp can be spoken to");
            if talk != "null" {
                assert!(talk.contains("How are you?") && talk.contains(&format!("do talk {}", s.id)) && !talk.contains("{p") && !talk.contains("{t"), "{talk}");
                met += 1;
            }
        }
        assert!(met > 3, "{met}");
        assert_eq!((meet(&w, who), meet(&w, u32::MAX)), ("null".into(), "null".into()));
    }

    #[test]
    fn the_door_and_what_lies_behind_it() {
        let (mut w, who) = lived();
        let x = w.population().find(|s| s.alive && s.is_adult() && s.id != who && !social::close_kin(s, w.sim(who))).unwrap().id;
        let room = |w: &World, ours| {
            let names = Names::of(w, std::iter::empty());
            inside(w, w.living.as_ref().unwrap(), &names, x, &[w.sim(x)], ours)
        };
        w.living.as_mut().unwrap().regard.insert(x, -1.0);
        w.sim_mut(x).father = Some(who);
        assert!(room(&w, true).contains(r#""open":true,"why":null"#));
        assert!(room(&w, false).contains(r#""open":false,"why":""#));
        w.living.as_mut().unwrap().regard.insert(x, 1.0);
        w.sim_mut(x).store = 1.25;
        w.sim_mut(x).grain = 2.25;
        w.sim_mut(x).goods.fill(1);
        w.sim_mut(x).goods[Artifact::Bow as usize] = 8;
        let view = room(&w, false);
        assert!(view.contains(r#""open":true,"why":null,"food":3.5"#));
        assert!(view.contains(&format!(r#""goods":[["{}",8]"#, Artifact::Bow.name())));
        assert_eq!(view.matches(r#"[""#).count(), 12);
        w.sim_mut(x).age = ages::BIRTH;
        assert!(room(&w, false).contains(r#""open":false"#));
    }

    #[test]
    fn somebody_carries_the_smallest() {
        let (mut w, who) = lived();
        let c = w.sim(who).camp;
        let grown: Vec<SimId> = w.population().filter(|s| s.alive && s.is_adult() && s.camp == c && s.id != who).map(|s| s.id).collect();
        let (mother, baby) = (grown[0], grown[1]);
        w.sim_mut(baby).age = ages::BIRTH + 23;
        w.sim_mut(baby).mother = Some(mother);
        let on = |w: &World| { let folk: Vec<&Sim> = w.population().filter(|s| s.alive && s.camp == c).collect(); carrier(w, &folk, w.sim(baby)) };
        assert_eq!(on(&w), Some(mother));
        assert!(scene(&w).contains(&format!(r#""on":{mother}}}"#)));
        w.sim_mut(mother).alive = false;
        assert_ne!(on(&w), Some(mother));
        w.sim_mut(baby).age += 1;
        assert_eq!(on(&w), None);
    }

    #[test]
    fn walking_about_changes_nothing() {
        let (mut w, who) = lived();
        let (mut looked, _) = lived();
        for _ in 0..12 {
            scene(&looked);
            for x in 0..looked.sims.len() as SimId { meet(&looked, x); }
            looked.step();
            w.step();
        }
        assert_eq!(looked.fingerprint(), w.fingerprint());
        looked.living = None;
        assert_eq!((scene(&looked), meet(&looked, who)), ("null".into(), "null".into()));
    }

    #[test]
    fn people_speak_of_wrongs_only_to_those_they_trust() {
        let (mut w, who) = lived();
        let t = home(&w, who).unwrap();
        let camp = w.sim(who).camp;
        let folk: Vec<SimId> = w.tribe_population(&w.tribes[t]).filter(|s| s.alive && s.is_adult() && s.camp == camp && s.id != who).map(|s| s.id).collect();
        let (x, y) = (folk[0], folk[1]);
        w.sim_mut(x).grudges = vec![violence::Grudge { against: y, weight: 0.9, cause: Cause::Rustled, feud: None }];
        w.living.as_mut().unwrap().regard.insert(x, -1.0);
        assert!(meet(&w, x).contains("my own business"));
        w.living.as_mut().unwrap().regard.insert(x, 1.0);
        assert!(meet(&w, x).contains("took my animals"));
        w.sim_mut(x).grudges[0].against = who;
        assert!(meet(&w, x).contains("You took my animals, and I have not forgotten it"));
    }
}
