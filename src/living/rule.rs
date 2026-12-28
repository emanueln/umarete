//! What the person in the seat can decide between months.
use super::*;

#[derive(Debug, Default)]
pub(crate) struct Orders {
    pub(super) party: bool,
    pub sharing: Option<Policy>,
    pub dues: Option<u32>,
    pub tribute: Option<u32>,
    heirs: Vec<SimId>,
    preferred: Option<SimId>,
    custom: Option<String>,
    call: Option<Result<String, &'static str>>,
    defied: Vec<SimId>,
    when: u32,
    faces: BTreeMap<SimId, Option<f64>>,
    pub(super) holds: (usize, usize),
}

pub(crate) fn orders(w: &World, id: SimId) -> Option<&Orders> {
    w.living.as_ref().filter(|l| l.who == id).map(|l| &l.orders)
}

// The heads who held back this month, before the people go their separate ways.
pub(crate) fn defied(w: &mut World, heads: Vec<SimId>) {
    let l = w.living.as_mut().unwrap();
    if !heads.is_empty() && heads != l.orders.defied {
        let names = heads.iter().take(3).map(|&x| person(x)).collect::<Vec<_>>().join(", ");
        let more = if heads.len() > 3 { format!(" and {} more", heads.len() - 3) } else { String::new() };
        l.tidings.push((w.month + 1, -1, format!("Defiance over dues from {names}{more}")));
        l.proposed = true;
    }
    l.orders.when = w.month + 1;
    l.orders.defied = heads;
}

pub(super) fn weigh(w: &mut World, l: &mut Living, f: &social::Factions) {
    let o = &mut l.orders;
    match crate::heirs::can_name(w, f, l.who) {
        Ok(ids) => { o.heirs = ids; o.custom = None; }
        Err(why) => { o.heirs.clear(); o.custom = Some(why); }
    }
    o.preferred = crate::heirs::wish(w, l.who, &o.heirs);
    o.call = Some(crate::corvee::order(w, false));
    o.faces.clear();
    if o.when != w.month { o.defied.clear(); }
    o.defied.retain(|&x| w.sim(x).alive && f.pos_of(x).is_some() && !w.sim(x).is_bound(w.month)
        && !w.sim(x).sits_out && !crate::missions::bystander(w, x) && household::owes_tribute(w, l.who, x));
    if let Some(i) = f.pos_of(l.who) {
        for &x in &o.defied {
            o.faces.insert(x, politics::face_odds(w, f, i, f.pos_of(x).unwrap()));
        }
    }
    l.orders.holds = f.pos_of(l.who).map_or((0, 0), |i| politics::likely_to_hold_back(w, f, i));
}

const DUES: [u32; 5] = [0, 5, 10, 20, 30];
const TRIBUTE: [u32; 5] = [0, 5, 10, 15, 20];

pub(super) fn deeds(w: &World) -> Vec<Deed> {
    let mut deeds: Vec<_> = Policy::ALL.into_iter().map(Share).collect();
    deeds.extend(DUES.map(Dues));
    if w.cfg.tributaries { deeds.extend(TRIBUTE.map(Tribute)); }
    deeds.push(Call);
    for &x in &w.living.as_ref().unwrap().orders.defied { deeds.extend([BuyOff(x), Face(x), Ignore(x)]); }
    let o = &w.living.as_ref().unwrap().orders;
    if crate::honors::on(w) {
        let l = w.living.as_ref().unwrap();
        let t = w.tribe_around(l.who);
        deeds.extend(crate::honors::waiting(w, t.id).flat_map(|c| [Triumph(c.general, true), Triumph(c.general, false)]));
        deeds.extend(t.members.iter().copied().filter(|&x| crate::honors::may_be_first(w, t, x).is_ok()).map(Honor));
    }
    deeds.push(Heir(None));
    deeds.extend(o.heirs.iter().map(|&x| Heir(Some(x))));
    deeds
}

pub(super) fn offer(w: &World, l: &Living, d: Deed) -> Result<Offer, String> {
    let id = l.who;
    let t = w.tribe_around(id);
    require(t.chief == Some(id), "only the ruler can give that order")?;
    let mut o = Offer::default();
    match d {
        Triumph(x, yes) => {
            let c = crate::honors::waiting(w, t.id).find(|c| c.general == x).ok_or("they have not asked for a triumph")?;
            o.on = c.word == Some(yes);
            o.says = if yes { "You give the feast. The town and the host think better of you, and the host loves them the more." } else { "They won't forget it, and nor will those who marched with them." }.into();
        }
        Honor(x) => {
            crate::honors::may_be_first(w, t, x)?;
            o.on = w.honors.named.contains(&x);
            o.says = "One living person can have this honor. People will sooner listen to them, and have them lead.".into();
        }
        Heir(None) => {
            if let Some((_, x)) = t.wish.filter(|&(by, _)| by == id) {
                let weight = if let Some(why) = &l.orders.custom { why.as_str() }
                    else if !l.orders.heirs.contains(&x) { "they can no longer stand" }
                    else { "your followers may heed your wish" };
                o.says = format!("You named {}. Today, {weight}.", w.sim(x).name);
            } else {
                if let Some(why) = &l.orders.custom { return Err(why.clone()); }
                let x = l.orders.preferred.ok_or("there is no one to name")?;
                return Err(format!("you have named no one. Left to yourself you would favour {}", w.sim(x).name));
            }
        }
        Heir(Some(x)) => {
            if let Some(why) = &l.orders.custom { return Err(why.clone()); }
            require(x != id && t.members.contains(&x), "choose another of your people")?;
            let s = w.sim(x);
            require(s.alive && s.is_adult() && !s.is_bound(w.month), "only a free grown person can stand")?;
            require(l.orders.heirs.contains(&x), "they have no claim by kin, following, guild or warband")?;
            o.on = t.wish == Some((id, x));
            o.says = format!("Age {}. Loyal followers give your wish weight if they still stand. The estate passes as before.", years(s));
        }
        Call => o.says = l.orders.call.clone().unwrap_or(Err("no work is planned"))?,
        BuyOff(x) | Face(x) | Ignore(x) => {
            let odds = l.orders.faces.get(&x).ok_or("they have no defiance to answer this month")?;
            match d {
                BuyOff(_) => {
                    let food = w.sim(id).store.min(1.0);
                    require(food > 0.0, "you have no food of your own to give")?;
                    o.says = format!("Give {food:.2} months of food to halve their grievance.");
                }
                Face(_) => {
                    o.odds = Some(odds.ok_or("their side is at least as strong as yours")?);
                    o.says = "Win and they submit if they live. Lose and you give up the seat. People may die.".into();
                }
                _ => o.says = "Leave their refusal unanswered this month.".into(),
            }
        }
        Share(p) => {
            if let Some(fixed) = w.cfg.forced_policy { return Err(format!("sharing is fixed at {}", fixed.name())); }
            if w.month < t.concession_until { return Err(format!("you owe equal shares for {} more months", t.concession_until - w.month)); }
            o.on = t.policy == p;
            o.says = match p {
                Policy::Merit => "Keep what you gather. Give no relief from your store.",
                Policy::Equal => "Share in proportion to what each lacks.",
                Policy::Need => "Feed children and pregnant women first, then the hungriest.",
                Policy::KinFirst => "Keep relief for your family and direct followers.",
            }.into();
            if o.on {
                o.says.push_str(if l.orders.sharing.is_some() { " Your standing order." } else { " In force now." });
                if w.cfg.household_stores {
                    o.says.push_str(&format!(" Houses follow {} custom. They may take up your way after years in the seat.", t.sharing.name()));
                }
            }
        }
        Dues(n) => {
            require(DUES.contains(&n) && n as f32 <= politics::MAX_TRIBUTE * 100.0, "choose dues of 0, 5, 10, 20 or 30 percent")?;
            o.on = l.orders.dues == Some(n);
            if n == 0 {
                let (hold, all) = l.orders.holds;
                let rate = politics::tribute_rate(w, id) * 100.0;
                let who = if all == 0 { "Nobody owes you dues yet.".into() } else { format!("{hold} of {all} heads would offer less than half, whatever rate you ask.") };
                o.says = format!("Now {rate:.1}% of the harvest before allowances. {who} Taking more leaves less to eat. Dues you keep can breed resentment.");
            }
        }
        Tribute(n) => {
            require(w.cfg.tributaries, "no people pays tribute here")?;
            require(TRIBUTE.contains(&n), "choose tribute of 0, 5, 10, 15 or 20 percent")?;
            o.on = l.orders.tribute == Some(n);
            if n == 0 {
                let rate = crate::tribute::share(w, id) * 100.0;
                o.says = format!("Now {rate:.1}% of stores and grain every six months. Hungry peoples are readier to break away.");
            }
        }
        _ => unreachable!(),
    }
    Ok(o)
}

pub(super) fn give(w: &mut World, d: Deed) -> Result<String, String> {
    let l = w.living.as_mut().unwrap();
    let id = l.who;
    let orders = &mut l.orders;
    Ok(match d {
        Triumph(x, yes) => {
            crate::honors::answer(w, x, yes);
            if yes { format!("You gave word that {} may come home in triumph", person(x)) } else { format!("You refused {} a triumph", person(x)) }
        }
        Honor(x) => {
            w.honors.named = vec![x];
            format!("You gave word that {} be honored for life", person(x))
        }
        Heir(x) => {
            w.tribe.wish = x.map(|x| (id, x));
            x.map_or_else(|| "You took back your nomination".into(), |x| format!("You asked your followers to back {}", person(x)))
        }
        Call => crate::corvee::order(w, true)?,
        Ignore(x) => {
            orders.defied.retain(|&a| a != x);
            format!("You let {} be", person(x))
        }
        BuyOff(x) => {
            orders.defied.clear();
            crate::network::buy_off(w, id, x);
            w.stats.defiant_bought_off += 1;
            format!("You bought off {}", person(x))
        }
        Face(x) => {
            orders.defied.clear();
            if politics::face(w, id, x) { format!("You beat {}", person(x)) }
            else { format!("{} beat you and you lost the seat", person(x)) }
        }
        Share(p) => {
            orders.sharing = Some(p);
            w.tribe.policy = p;
            format!("You gave your word on food: {}", Share(p).label(w).to_lowercase())
        }
        Dues(n) => { orders.dues = Some(n); format!("You set dues at {n}%") }
        Tribute(n) => { orders.tribute = Some(n); format!("You set tribute at {n}%") }
        _ => unreachable!(),
    })
}
