//! What this month asks of whoever is played. Everything here has already happened in the
//! world or is so there: nothing is made up to have something to ask, and no dice are thrown.
//! An answer is a deed like any other. To let the month turn is an answer too.
use super::*;
use violence::Cause;

/// How many things ask for an answer in one month.
const MOST: usize = 2;
/// How well someone must think of you to turn to you when they are in need.
const CLOSE: f32 = 0.5;
/// What it costs you with someone to stay away when they were in need.
const SLIGHT: f32 = 0.1;
/// The least chance that someone would have you, or teach you, worth bringing up.
const LIKELY: f64 = 0.25;
/// Followers who make someone worth following.
const FOLLOWING: usize = 2;
/// The least grudge between two others that people talk about.
const TALKED: f32 = 0.3;
/// The least chance at the seat worth lying awake over.
const TEMPTING: f64 = 0.25;
/// Food people keep back when someone comes asking.
const KEEPS: f32 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Kind { Betrayed, Suitor, Ill, Starving, Hungry, Wronged, Enemy, War, Seat, Love, Quarrel, Patron, Lesson }

impl Kind {
    /// Months before the same person brings the same matter up again.
    fn rests(self) -> u32 {
        match self {
            Self::Betrayed => 0,
            Self::Ill | Self::Starving | Self::Hungry => 3,
            Self::Suitor | Self::War => 6,
            Self::Wronged | Self::Enemy | Self::Love | Self::Lesson => 18,
            Self::Quarrel => 12,
            Self::Seat | Self::Patron => 36,
        }
    }

    /// What comes of letting it be.
    fn leave(self) -> &'static str {
        match self {
            Self::Betrayed => "Say nothing, and you stay married with the grudge between you.",
            Self::Suitor => "Say nothing, and he may go on hoping.",
            Self::Ill | Self::Hungry => "Do nothing, and they will think less of you.",
            Self::Starving => "Do nothing, and hope for better hunting.",
            Self::Wronged => "Do nothing, and you go on carrying it.",
            Self::Enemy => "Do nothing, and they may act on it.",
            Self::War => "Do nothing, and you go if you are called.",
            Self::Seat => "Do nothing, and things stay as they are.",
            Self::Quarrel => "Stay out of it, and it runs its own course.",
            Self::Patron => "Say nothing, and you go on answering to nobody.",
            Self::Love => "Say nothing, and they may marry another.",
            Self::Lesson => "Let it be, and you may still ask another time.",
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct Moment {
    kind: Kind,
    pub who: SimId,
    says: String,
    pub deeds: Vec<Deed>,
}

/// Whoever is played finds out what they will do about a husband or wife who strayed, instead
/// of their nature settling it. Returns whether it is now theirs to settle.
pub(crate) fn betrayed(w: &mut World, wronged: SimId, strayed: SimId, rival: SimId) -> bool {
    if !w.cfg.situations || !is(w, wronged) || ![wronged, strayed, rival].iter().all(|&x| vice::of_age(w.sim(x))) { return false; }
    w.living.as_mut().unwrap().betrayed = Some((strayed, rival));
    true
}

/// The month is over: who was left waiting for help?
pub(super) fn close(w: &mut World) {
    for m in std::mem::take(&mut w.living.as_mut().unwrap().moments) {
        // Whoever got well, or was fed by somebody else, no longer needs you.
        let x = w.sim(m.who);
        let in_need = match m.kind {
            Kind::Ill => x.ill_until >= w.month,
            Kind::Hungry => x.starvation > 0.0,
            _ => false,
        };
        if in_need && x.alive {
            feel(w, m.who, -SLIGHT);
            w.living.as_mut().unwrap().tidings.push((w.month, -1, format!("You did nothing for {}, who needed you", person(m.who))));
        }
    }
}

/// What someone would give you to eat, and the chance that they do.
pub(super) fn begging(w: &World, id: SimId, x: SimId, regard: f64) -> Result<f64, String> {
    require(household::owner(w, id) != household::owner(w, x), "you already share a store")?;
    require(w.sim(household::owner(w, x)).store >= KEEPS, "they have none to spare")?;
    Ok((regard * (0.4 + 0.008 * w.sim(x).t(Trait::Generosity) as f64)).min(1.0))
}

fn candidates(w: &World, l: &Living) -> Vec<Moment> {
    let id = l.who;
    let s = w.sim(id);
    let mut all = Vec::new();
    let Some(t) = home(w, id).filter(|_| s.is_adult() && !s.is_bound(w.month)) else { return all };
    let tribe = &w.tribes[t];
    let mut ask = |kind, who, says: String, deeds: Vec<Deed>| all.push(Moment { kind, who, says, deeds });
    let folk: Vec<&Sim> = w.tribe_population(tribe).filter(|b| b.alive && b.is_born() && b.id != id && camp::within_reach(w, id, b.id)).collect();
    // The fondest first.
    let mut fond: Vec<(&Sim, f32)> = folk.iter().map(|&b| (b, regard(w, l, b.id))).collect();
    fond.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.id.cmp(&b.0.id)));

    if let Some((x, rival)) = l.betrayed.filter(|&(x, _)| marriage::married(s, x)) {
        ask(Kind::Betrayed, x, format!("You have come to believe that {} has been with {}", person(x), person(rival)), vec![Part(x), Forgive(x), Challenge(rival)]);
    }
    if s.starvation > 0.0 {
        let mut deeds = vec![Work(Work::Hard)];
        deeds.extend(fond.iter().map(|x| Beg(x.0.id)).find(|&d| check(w, d).is_ok()));
        let taken = |x: SimId| crime::pickings(w, id, x).map_or(0.0, |p| p.1);
        deeds.extend(folk.iter().filter(|b| b.is_adult()).map(|b| b.id).max_by(|&a, &b| taken(a).total_cmp(&taken(b)).then(b.cmp(&a))).map(Steal));
        deeds.push(SellSelf);
        ask(Kind::Starving, id, "You are going hungry, and there is too little to eat at home".into(), deeds);
    }
    for &x in &l.suitors {
        ask(Kind::Suitor, x, format!("{} asks to marry you", person(x)), vec![Wed(x), Refuse(x)]);
    }
    for b in folk.iter().filter(|b| b.ill_until > w.month && (l.last.family.contains(&b.id) || b.patron == Some(id) || regard(w, l, b.id) >= CLOSE)) {
        ask(Kind::Ill, b.id, format!("{} is ill and asks for you", person(b.id)), vec![Tend(b.id), Gift(b.id, 1)]);
    }
    for &(b, r) in fond.iter().filter(|(b, r)| b.starvation > 0.0 && (b.patron == Some(id) || l.last.family.contains(&b.id) || *r >= CLOSE)) {
        let tie = if b.patron == Some(id) { ", who follows you," } else if r >= CLOSE { ", who thinks well of you," } else { "" };
        ask(Kind::Hungry, b.id, format!("{}{tie} is going hungry", person(b.id)), vec![Gift(b.id, 1), Gift(b.id, 2)]);
    }
    let mut grudges: Vec<_> = s.grudges.iter().filter(|g| !matches!(g.cause, Cause::Betrayed) && !marriage::married(s, g.against) && l.betrayed.is_none_or(|b| b.1 != g.against)).collect();
    grudges.sort_by(|a, b| b.weight.total_cmp(&a.weight).then(a.against.cmp(&b.against)));
    for g in grudges {
        ask(Kind::Wronged, g.against, format!("You still bear {} a grudge {}", person(g.against), petitioner::over(g)), vec![Challenge(g.against), Forgive(g.against)]);
    }
    for b in folk.iter().filter(|b| b.is_adult() && bears(b, id)) {
        ask(Kind::Enemy, b.id, format!("{} bears you a grudge {}", person(b.id), b.grudges.iter().find(|g| g.against == id).map_or_else(String::new, petitioner::over)), vec![Ask(b.id), Gift(b.id, 1), Challenge(b.id)]);
    }
    if let Some(leader) = sworn_leader(w, id)
        && w.chronicle.iter().rev().take_while(|e| e.month + 2 >= w.month).any(|e| e.kind == ChronicleKind::War && (e.tribe == tribe.id || e.battle.as_ref().is_some_and(|b| b.against == tribe.id))) {
        ask(Kind::War, leader, format!("There has been fighting, and {} may call on you to march", person(leader)), vec![RefuseMarch, QuitWarband]);
    }
    if l.seat.as_ref().is_some_and(|seat| seat.chance >= TEMPTING) {
        let says = tribe.chief.map_or_else(|| "Nobody leads your people, and some look to you".into(), |c| format!("You could take the seat from {}", person(c)));
        ask(Kind::Seat, tribe.chief.unwrap_or(id), says, vec![Seat]);
    }
    if s.partner.is_none() {
        for (b, _) in fond.iter().filter(|(b, _)| could_wed(w, s, b) && check(w, Wed(b.id)).is_ok_and(|o| o.odds >= Some(LIKELY))) {
            ask(Kind::Love, b.id, format!("{} looks kindly on you, and neither of you is married", person(b.id)), vec![Wed(b.id), Court(b.id)]);
        }
    }
    // Quarrels among those near you, the ones you know best first.
    for (x, _) in fond.iter().filter(|x| x.0.is_adult()) {
        for g in x.grudges.iter().filter(|g| g.weight >= TALKED && g.against != id && folk.iter().any(|b| b.id == g.against && b.is_adult())) {
            let y = g.against;
            ask(Kind::Quarrel, x.id, format!("{} bears {} a grudge {}, and looks to you", person(x.id), person(y), petitioner::over(g)), vec![Mend(x.id, y), Back(x.id, y)]);
        }
    }
    if s.patron.is_none() && tribe.chief != Some(id) && l.last.followers.is_empty() {
        let following = |x: SimId| w.tribe_population(tribe).filter(|b| b.alive && b.is_adult() && b.patron == Some(x)).count();
        if let Some((n, x)) = folk.iter().filter(|b| b.is_adult()).map(|b| (following(b.id), b.id)).filter(|x| x.0 >= FOLLOWING).max_by_key(|&(n, x)| (n, std::cmp::Reverse(x))) {
            ask(Kind::Patron, x, format!("{} leads {n} others and would have you too", person(x)), vec![Follow(x)]);
        }
    }
    for (b, _) in fond.iter().filter(|x| x.0.is_adult()) {
        if let Some(k) = Tech::ALL.into_iter().find(|&k| tech::knows(b.knows, k) && tech::can_learn(s.knows, k) && check(w, Learn(b.id, k)).is_ok_and(|o| o.odds >= Some(LIKELY))) {
            ask(Kind::Lesson, b.id, format!("{} offers to teach you {}", person(b.id), k.name()), vec![Learn(b.id, k)]);
        }
    }
    all
}

/// Look about for what needs an answer now that the month has turned.
pub(super) fn raise(w: &mut World) {
    if !w.cfg.situations || !is(w, w.living.as_ref().unwrap().who) { return; }
    let l = w.living.as_ref().unwrap();
    let mut chosen: Vec<Moment> = Vec::new();
    for mut m in candidates(w, l) {
        if chosen.len() == MOST { break; }
        if chosen.iter().any(|c| c.who == m.who) || l.raised.get(&(m.kind, m.who)).is_some_and(|&then| w.month < then + m.kind.rests()) { continue; }
        m.deeds.retain(|&d| check(w, d).is_ok());
        if !m.deeds.is_empty() { chosen.push(m); }
    }
    let l = w.living.as_mut().unwrap();
    l.betrayed = None;
    l.calls |= !chosen.is_empty();
    for m in &chosen { l.raised.insert((m.kind, m.who), w.month); }
    l.moments = chosen;
}

/// Something was done. Whatever it answered, or left nobody to answer, is over.
pub(super) fn answered(w: &mut World, d: Deed) {
    let mut open = std::mem::take(&mut w.living.as_mut().unwrap().moments);
    // More food than was offered is an answer as well.
    let gives = |m: &Moment| matches!(d, Gift(x, _) if x == m.who) && m.deeds.iter().any(|d| matches!(d, Gift(..)));
    open.retain(|m| !m.deeds.contains(&d) && !gives(m) && w.sim(m.who).alive);
    w.living.as_mut().unwrap().moments = open;
}

pub(super) fn show(w: &World, l: &Living, names: &Names) -> String {
    list(&l.moments, |m| format!(r#"{{"says":{},"leave":{},"deeds":{}}}"#,
        text(&names.told(&m.says, w.month, None)), text(m.kind.leave()), offers(w, m.deeds.iter().copied())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::tests::world;
    use crate::god::Act;
    use crate::sim::Sex;

    /// Everyone fed, well, single and without a quarrel, with nobody leading.
    fn quiet() -> (World, Vec<SimId>) {
        let (mut w, m) = world();
        w.tribes[0].chief = None;
        for &x in &m {
            let s = w.sim_mut(x);
            // Nobody to marry until a test brings a woman in.
            s.sex = Sex::Male;
            (s.partner, s.patron, s.starvation, s.store, s.knows) = (None, None, -0.8, 5.0, 0);
            (s.ill_until, s.sick) = (0, None);
            s.wives.clear();
            s.grudges.clear();
        }
        (w, m)
    }

    fn live(w: &mut World, id: SimId) { act(w, Act::Live(Some(id))).unwrap(); }
    fn kinds(w: &World) -> Vec<(Kind, SimId)> { w.living.as_ref().unwrap().moments.iter().map(|m| (m.kind, m.who)).collect() }
    fn feeling(w: &World, x: SimId) -> f32 { w.living.as_ref().unwrap().regard.get(&x).copied().unwrap_or(0.0) }

    #[test]
    fn a_quiet_month_asks_nothing() {
        let (mut w, m) = quiet();
        live(&mut w, m[0]);
        raise(&mut w);
        assert_eq!(kinds(&w), []);
        assert!(!w.living.as_ref().unwrap().calls);
    }

    #[test]
    fn a_hungry_follower_is_fed_or_remembers_it() {
        let (mut w, m) = quiet();
        w.sim_mut(m[2]).patron = Some(m[0]);
        w.sim_mut(m[2]).starvation = 0.3;
        live(&mut w, m[0]);
        raise(&mut w);
        assert_eq!(kinds(&w), [(Kind::Hungry, m[2])]);
        assert!(w.living.as_ref().unwrap().calls);
        act(&mut w, Act::Do(Gift(m[2], 1))).unwrap();
        assert_eq!(kinds(&w), []);
        let fed = feeling(&w, m[2]);
        close(&mut w);
        assert_eq!(feeling(&w, m[2]), fed);
        // It rests a while, then the same need is left to itself.
        raise(&mut w);
        assert_eq!(kinds(&w), []);
        w.month += Kind::Hungry.rests();
        w.sim_mut(m[2]).starvation = 0.3;
        raise(&mut w);
        assert_eq!(kinds(&w), [(Kind::Hungry, m[2])]);
        close(&mut w);
        assert!((feeling(&w, m[2]) - (fed - SLIGHT)).abs() < 1e-6);
    }

    #[test]
    fn giving_more_than_was_asked_is_an_answer_and_nobody_minds_who_was_fed_by_others() {
        let (mut w, m) = quiet();
        w.sim_mut(m[2]).patron = Some(m[0]);
        w.sim_mut(m[2]).starvation = 0.3;
        w.sim_mut(m[0]).store = 9.0;
        live(&mut w, m[0]);
        raise(&mut w);
        act(&mut w, Act::Do(Gift(m[2], 3))).unwrap();
        assert_eq!(kinds(&w), []);
        // Somebody else gets there first.
        w.month += Kind::Hungry.rests();
        w.sim_mut(m[2]).starvation = 0.3;
        raise(&mut w);
        assert_ne!(kinds(&w), []);
        let before = feeling(&w, m[2]);
        w.sim_mut(m[2]).starvation = 0.0;
        close(&mut w);
        assert_eq!(feeling(&w, m[2]), before);
    }

    #[test]
    fn you_decide_what_to_do_about_a_faithless_spouse() {
        for answer in 0..2 {
            let (mut w, m) = quiet();
            w.sim_mut(m[1]).sex = Sex::Female;
            marriage::marry(&mut w, m[0], m[1]);
            live(&mut w, m[0]);
            violence::resent(&mut w, m[0], m[1], 0.6, Cause::Betrayed);
            assert!(!betrayed(&mut w, m[4], m[1], m[2]), "only for whoever is played");
            assert!(betrayed(&mut w, m[0], m[1], m[2]));
            raise(&mut w);
            assert_eq!(kinds(&w), [(Kind::Betrayed, m[1])]);
            act(&mut w, Act::Do([Part(m[1]), Forgive(m[1])][answer])).unwrap();
            assert_eq!(marriage::married(w.sim(m[0]), m[1]), answer == 1);
            assert_eq!(kinds(&w), []);
        }
    }

    #[test]
    fn the_hungry_may_ask_for_food_that_someone_has() {
        let (mut w, m) = quiet();
        w.sim_mut(m[0]).starvation = 0.4;
        w.sim_mut(m[0]).store = 0.0;
        live(&mut w, m[0]);
        raise(&mut w);
        let deeds = w.living.as_ref().unwrap().moments[0].deeds.clone();
        let x = deeds.iter().find_map(|&d| if let Beg(x) = d { Some(x) } else { None }).unwrap();
        let all = |w: &World| m.iter().map(|&x| w.sim(x).store).sum::<f32>();
        let before = all(&w);
        for _ in 0..8 { act(&mut w, Act::Do(Beg(x))).unwrap(); }
        assert!(w.sim(household::owner(&w, m[0])).store > 0.0, "nobody gave in eight times");
        assert!((all(&w) - before).abs() < 1e-3, "food came from nowhere");
        w.sim_mut(x).store = 0.0;
        assert!(check(&w, Beg(x)).is_err());
    }

    #[test]
    fn the_young_are_not_asked_to_marry() {
        let (mut w, m) = quiet();
        w.sim_mut(m[1]).sex = Sex::Female;
        live(&mut w, m[0]);
        for &x in &m { feel(&mut w, x, 0.6); }
        raise(&mut w);
        assert!(kinds(&w).iter().any(|k| k.0 == Kind::Love));
        let (mut w, m) = quiet();
        w.sim_mut(m[1]).sex = Sex::Female;
        w.sim_mut(m[0]).age = ages::BIRTH + 17 * 12;
        live(&mut w, m[0]);
        for &x in &m { feel(&mut w, x, 0.6); }
        raise(&mut w);
        assert!(!kinds(&w).iter().any(|k| k.0 == Kind::Love));
    }

    #[test]
    fn a_quarrel_is_mended_or_a_side_is_taken() {
        let (mut w, m) = quiet();
        violence::resent(&mut w, m[2], m[4], 0.8, Cause::Cheated);
        live(&mut w, m[0]);
        raise(&mut w);
        let quarrel = w.living.as_ref().unwrap().moments.iter().find(|k| k.kind == Kind::Quarrel).unwrap().clone();
        assert_eq!((quarrel.who, &quarrel.deeds[..]), (m[2], &[Mend(m[2], m[4]), Back(m[2], m[4])][..]));
        act(&mut w, Act::Do(Back(m[2], m[4]))).unwrap();
        assert!(feeling(&w, m[2]) > 0.1 && feeling(&w, m[4]) < -0.1);
        assert!(check(&w, Back(m[2], m[4])).is_err(), "once is enough");
        for _ in 0..6 { if bears(w.sim(m[2]), m[4]) { act(&mut w, Act::Do(Mend(m[2], m[4]))).unwrap(); } }
        assert!(!bears(w.sim(m[2]), m[4]), "nothing came of six talks");
        assert!(check(&w, Mend(m[2], m[4])).is_err());
    }

    #[test]
    fn switched_off_nothing_is_asked() {
        let (mut w, m) = quiet();
        w.cfg.situations = false;
        w.sim_mut(m[2]).patron = Some(m[0]);
        w.sim_mut(m[2]).starvation = 0.3;
        w.sim_mut(m[1]).sex = Sex::Female;
        live(&mut w, m[0]);
        marriage::marry(&mut w, m[0], m[1]);
        assert!(!betrayed(&mut w, m[0], m[1], m[2]));
        raise(&mut w);
        assert_eq!(kinds(&w), []);
    }
}
