//! What the person in the seat can decide between months.
use super::*;

#[derive(Debug, Default)]
pub(crate) struct Orders {
    pub sharing: Option<Policy>,
    pub dues: Option<u32>,
    pub tribute: Option<u32>,
    pub(super) holds: (usize, usize),
}

pub(crate) fn orders(w: &World, id: SimId) -> Option<&Orders> {
    w.living.as_ref().filter(|l| l.who == id).map(|l| &l.orders)
}

pub(super) fn weigh(w: &mut World, l: &mut Living, f: &social::Factions) {
    l.orders.holds = f.pos_of(l.who).map_or((0, 0), |i| politics::likely_to_hold_back(w, f, i));
}

const DUES: [u32; 5] = [0, 5, 10, 20, 30];
const TRIBUTE: [u32; 5] = [0, 5, 10, 15, 20];

pub(super) fn deeds(w: &World) -> Vec<Deed> {
    let mut deeds: Vec<_> = Policy::ALL.into_iter().map(Share).collect();
    deeds.extend(DUES.map(Dues));
    if w.cfg.tributaries { deeds.extend(TRIBUTE.map(Tribute)); }
    deeds
}

pub(super) fn offer(w: &World, l: &Living, d: Deed) -> Result<Offer, String> {
    let id = l.who;
    let t = w.tribe_around(id);
    require(t.chief == Some(id), "only the ruler can give that order")?;
    let mut o = Offer::default();
    match d {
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
                o.says = format!("Now {rate:.1}% of the harvest before allowances. {hold} of {all} heads would pay less than half at any rate. Taking more leaves less to eat. Dues you keep can breed resentment.");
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
    let orders = &mut w.living.as_mut().unwrap().orders;
    Ok(match d {
        Share(p) => {
            orders.sharing = Some(p);
            w.tribe.policy = p;
            format!("You ordered {} sharing", p.name())
        }
        Dues(n) => { orders.dues = Some(n); format!("You set dues at {n}%") }
        Tribute(n) => { orders.tribute = Some(n); format!("You set tribute at {n}%") }
        _ => unreachable!(),
    })
}
