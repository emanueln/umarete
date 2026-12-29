//! The live view: a world in a browser page, watched as it runs.
//!
//! `live.html` keeps a world in a worker, moves it on a month at a time and asks
//! for a `view` of it as JSON to draw. A view only reads: watching a world
//! changes nothing in it, so a seed gives the same history as on the command
//! line (the fingerprints both show can be compared). When someone turns to its
//! chronicle, or looks back at an earlier year, the page asks for the history so far
//! (`chronicle::data`), and `--chronicle` writes that same page with a history in it
//! and no world. `live.sh` builds the page.

use crate::arrivals;
use crate::eras::{ERAS, Era};
use crate::levant;
use crate::market;
use crate::coin;
use crate::pricefix;
use crate::luxury::{self, Luxury};
use crate::reputation;
use crate::speculation;
use crate::starts;
use crate::statecraft;
use crate::sieges;
use crate::piracy;
use crate::arms;
use crate::letters;
use crate::civic;
use crate::distinct;
use crate::ships;
use crate::cloth;
use crate::nomads;
use crate::better_farming;
use crate::earthworks;
use crate::epithets;
use crate::homes;
use crate::kidnap;
use crate::bandits::{AmbushEvent, Hideout};
use crate::belief::{self, Monument};
use crate::bondage::{self, Kind};
use crate::camp;
use crate::chronicle::{self, KINDS, list, or_null, text};
use crate::culture::{self, HIERARCHY};
use crate::diet;
use crate::god;
use crate::guilds::{self, Guild, GuildKind};
use crate::interest;
use crate::herds;
use crate::intertribal;
use crate::land::{self, NO_OWNER};
use crate::nobility::{self, NobleHouse};
use crate::offmap;
use crate::pantheon;
use crate::publicworks;
use crate::patronage;
use crate::ventures;
use crate::outcasts;
use crate::sim::{Sim, SimId};
use crate::specialists::{self, Role};
use crate::steel;
use crate::tech::{self, Artifact, Tech};
use crate::tolls;
use crate::tools;
use crate::trade;
use crate::urban::{self, Tier};
use crate::vice;
use crate::warbands::{self, Warband};
use crate::world::{Config, Tribe, World};
use std::cell::RefCell;
use std::collections::BTreeMap;

/// Fill in the names a chronicle text leaves open.
/// People go by what they were called in that `month`.
pub(crate) fn told(world: &World, s: &str, month: u32) -> String {
    told_as(world, s, |id| epithets::called(world, id, month))
}

/// The same, with people called as `called` has it.
pub(crate) fn told_as(world: &World, s: &str, called: impl Fn(SimId) -> String) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(at) = rest.find('{') {
        out.push_str(&rest[..at]);
        let Some(end) = rest[at..].find('}').map(|e| at + e) else { break };
        let (kind, id) = rest[at + 1..end].split_at(1);
        match (kind, id.parse::<u32>()) {
            ("p", Ok(id)) => out.push_str(&called(id)),
            ("t", Ok(id)) => out.push_str(world.lineage.iter().find(|b| b.id == id).map_or("outcasts", |b| &b.name)),
            _ => out.push_str(&rest[at..=end]),
        }
        rest = &rest[end + 1..];
    }
    out + rest
}

/// Who of a tribe lives on which parcel.
fn homes<'a>(world: &'a World, tribe: &'a Tribe) -> BTreeMap<usize, Vec<&'a Sim>> {
    let mut at: BTreeMap<usize, Vec<&Sim>> = BTreeMap::new();
    for s in world.tribe_population(tribe).filter(|s| s.camp < world.land.len()) {
        at.entry(s.camp).or_default().push(s);
    }
    at
}

/// How large the settlement a tribe has on a parcel is. Outcasts have none, even
/// where they camp by one.
fn settlement(world: &World, tribe: &Tribe, cell: usize) -> Tier {
    if tribe.outcast.is_some() { Tier::Camp } else { urban::tier(world, cell) }
}

/// One camp as `[parcel, people, farmers, goats, cattle, wall %, head, tier, drains %]`.
fn camps(world: &World, tribe: &Tribe) -> String {
    list(homes(world, tribe), |(cell, people)| {
        let farmers = people.iter().filter(|s| diet::WAY_NAMES[s.way as usize] == "farmers").count();
        let herd = herds::kept_by(world, &people.iter().map(|s| s.id).collect::<Vec<SimId>>());
        // Somebody to tell the camp by as it moves: its eldest.
        let eldest = people.iter().max_by_key(|s| (s.age, s.id)).map(|s| s.id);
        let fort = 100.0 * camp::fort(world, cell);
        let tier = settlement(world, tribe, cell) as u8;
        let san = (urban::sanitation(world, cell) * 100.0).round() as u32;
        format!("[{cell},{},{farmers},{:.0},{:.0},{fort:.0},{},{tier},{san}]", people.len(), herd[0], herd[1], or_null(eldest))
    })
}

/// What a living polity is called in the live view, singular and plural.
pub(crate) fn polity_noun(world: &World, t: &Tribe) -> (&'static str, &'static str) {
    let era = if world.cfg.tech_eras { t.era } else { Era::Neolithic };
    let regime = (world.cfg.statecraft && t.state.regime != statecraft::Regime::Chiefs).then_some(t.state.regime);
    if era == Era::Iron && t.pays_to.is_none() && world.tribes.iter().any(|o| !o.members.is_empty() && o.pays_to.is_some_and(|p| p.to == t.id)) {
        return ("empire", "empires");
    }
    if era == Era::Copper && regime.is_none() && !t.chiefdom {
        return ("people", "peoples");
    }
    era.polity(regime)
}

fn tribe(world: &World, t: &Tribe) -> String {
    let people: Vec<&Sim> = world.tribe_population(t).collect();
    let adults: Vec<&&Sim> = people.iter().filter(|s| s.is_adult()).collect();
    let ways: Vec<usize> = (0..diet::WAYS).map(|w| people.iter().filter(|s| s.way as usize == w).count()).collect();
    // What at least a fifth of the grown-ups know how to do, and any craft that
    // is meant for a few and has a master.
    let known = Tech::ALL.into_iter().filter(|&k| {
        let n = adults.iter().filter(|s| tech::knows(s.knows, k)).count();
        // Without mining nobody has ore or salt to work.
        (k != Tech::Coinage || world.cfg.guilds)
            && (world.cfg.horses || !k.needs_horses())
            && (world.cfg.mining || !matches!(k, Tech::Copperworking | Tech::Saltmaking))
            && (steel::on(world) || k != Tech::Steelworking)
            && (world.cfg.brewing || k != Tech::Brewing)
            && (better_farming::on(world) || !matches!(k, Tech::Dairying | Tech::CropRotation | Tech::HeavyPlow))
            && (cloth::on(world) || !matches!(k, Tech::Weaving | Tech::Dyeing))
            && (ships::on(world) || !matches!(k, Tech::Sailing | Tech::Shipbuilding))
            && (civic::on(world) || !k.is_civic())
            && (arms::on(world) || !k.is_arms())
            && (5 * n >= adults.len().max(1) || k.is_learned() && n > 0)
    });
    let branch = world.lineage.iter().find(|b| b.id == t.id);
    let root = world.root_of(world.known_tribe(t.id)).unwrap_or(0);
    // Peoples of one root get shades of one colour, in order of founding.
    let shade = world.lineage.iter().filter(|b| b.root == root && b.id < t.id).count();
    let hungry = adults.iter().filter(|s| s.starvation > 0.0).count();
    let relations = list(world.tribes.iter().filter(|o| o.id != t.id && world.relation(t.id, o.id).abs() >= 0.05), |o| {
        format!("[{},{:.2}]", o.id, world.relation(t.id, o.id))
    });
    let doing = |role| people.iter().filter(|s| s.role == Some(role)).count();
    // Without specialists nothing is kept track of, so the page has nothing to tell.
    let gini = if world.cfg.specialists { specialists::tribe_gini(world, &t.members) } else { 0.0 };
    // The faith it goes by, if belief is on and it has one.
    let faith = Some(t.faith).filter(|&f| world.cfg.belief && f != belief::NO_FAITH);
    let info = faith.and_then(|f| world.faiths.iter().find(|i| i.id == f));
    let monuments = shown_monuments(world).filter(|&(c, m)| world.land.owner[c] == t.id && Some(m.faith) == faith).count();
    let tenets = info.map(belief::describe_tenets).filter(|s| !s.is_empty());
    // Likewise without writing: no scribes, no records, and no plots to tell apart.
    let records = if world.cfg.writing { t.records } else { 0.0 };
    let plots = |titled: bool| {
        let fields = people.iter().filter(|_| world.cfg.writing).flat_map(|s| &s.fields);
        fields.filter(|f| f.titled == titled).map(|f| f.plots).sum::<u32>()
    };
    // Its villages and towns, and the waste and drains where its people live,
    // on the average.
    let at = homes(world, t);
    let settlements = |tier| at.keys().filter(|&&c| settlement(world, t, c) == tier).count();
    let lived_in = |f: &dyn Fn(usize) -> f32| {
        let (sum, n) = at.iter().fold((0.0, 0), |(sum, n), (&c, who)| (sum + f(c) * who.len() as f32, n + who.len()));
        sum / n.max(1) as f32
    };
    let filth = if world.cfg.urbanisation { lived_in(&|c| world.land.filth[c]) } else { 0.0 };
    let sanitation = 100.0 * lived_in(&|c| urban::sanitation(world, c));
    // Its warbands, the living people in them, and whether its chief leads one.
    let bands: Vec<&Warband> = shown_warbands(world).filter(|b| t.members.contains(&b.captain)).collect();
    let warriors: usize = bands.iter().map(|b| sworn(world, b)).sum();
    let warchief = t.chief.is_some_and(|c| bands.iter().any(|b| b.captain == c) && warbands::led_by(world, c).is_some());
    let kept = |trade| world.houses.iter().filter(|h| h.closed.is_none() && h.tribe == t.id && h.trade == trade).count();
    // Its guilds, and the coin in its people's purses, in their chests and in an empty seat.
    let chests: Vec<f32> = shown_guilds(world).filter(|(_, g)| g.tribe == t.id).map(|(_, g)| g.coffer).collect();
    let purses = people.iter().filter(|_| guilds::on(world)).fold(0.0, |sum, s| sum + s.coin);
    let (houses, coin) = (chests.len(), chests.iter().fold(purses, |sum, c| sum + c) + if guilds::on(world) { crate::privy::waiting(world, t.id).coin } else { 0.0 });
    let coin = world.coins(coin);
    // Those owned, those working something off, and the women kept as concubines.
    let held = |f: &dyn Fn(&Sim) -> bool| people.iter().filter(|s| world.cfg.bondage && f(s)).count();
    let slaves = held(&bondage::is_slave);
    let indentured = held(&|s| s.bond.is_some_and(|b| matches!(b.kind, Kind::Debt | Kind::Penal)));
    let concubines = held(&|s| s.concubine_of.is_some());
    let staff = crate::servants::shown(world, t);
    // Its horses and chariots, what it holds of rank, and its noble houses.
    let (horses, chariots) = stables(world, people.iter().copied());
    let held_rank = world.cfg.hierarchy.then_some(t.customs[HIERARCHY]);
    let order = held_rank.map(|h| {
        if h <= nobility::EGALITARIAN {
            "egalitarian"
        } else if h >= nobility::ARISTOCRATIC {
            "aristocratic"
        } else {
            "mixed"
        }
    });
    let (scrolls, sworn) = letters::shown(world, t);
    let nobles = shown_houses(world).filter(|h| h.tribe == t.id).count();
    // What the tribe speaks, and who in it speaks otherwise.
    let tongue = if world.cfg.tongues { world.tongue_name(t.language.family) } else { "" };
    let tongues = minority_tongues(world, t.language.family, &people);
    // And what its cult is called, where the island has the old cults.
    let named = |f: u32| crate::heresies::name(world, f).or_else(|| levant::cult_name(world, f)).map(|c| if pantheon::on(world) { pantheon::name(world, f) } else { c });
    let mut cult = faith.and_then(named).map_or_else(String::new, |c| format!("\"cult\":{},", text(&c)));
    // All its gods, as `[faith, share]`, the most worshipped first.
    if pantheon::on(world) {
        cult += &format!("\"gods\":{},", pantheon::shares_shown(pantheon::of_people(t)));
        cult += &crate::roles::shown_of(world, t);
        if crate::roles::on(world) {
            cult += &crate::calendar::shown(world, t);
        }
    }
    // What it pays in, and who has most to pay with.
    cult += &crate::money::shown(world, t);
    if world.cfg.realms {
        let provinces = list(&t.realm.provinces, |p| {
            format!("[{},{},{},{:.3},{}]", p.old, text(&p.name), or_null(p.governor), p.grievance, list(&p.cells, |c| c.to_string()))
        });
        cult += &format!("\"seat\":{},\"provinces\":{provinces},", or_null(t.realm.seat));
        if crate::socii::on(world) {
            cult += &format!("\"service\":{},", list(&t.realm.provinces, |p| p.service.shown()));
        }
        if crate::satraps::on(world) {
            cult += &format!("\"seat_fed\":{:.1},", t.realm.fed);
        }
    }
    cult += &common_food(world, t);
    if crate::spies::on(world) {
        // Informants who live there, and those it keeps among other peoples.
        let (here, kept) = crate::spies::of_tribe(world, t.id);
        cult += &format!("\"spies\":[{here},{kept}],");
    }
    let shady = format!("[{},{},{}]", kept(vice::Trade::Gaming), people.iter().filter(|s| s.sells_company).count(), kidnap::missing(world, t.id));
    let era_id = if world.cfg.tech_eras && t.outcast.is_none() { (t.era as u8).to_string() } else { "null".into() };
    let (polity_one, polity_many) = polity_noun(world, t);
    let polity = format!("\"era_id\":{era_id},\"polity\":[{},{}],", text(polity_one), text(polity_many));
    format!(
        "{{\"id\":{},\"outcast\":{},\"lord\":{},\"name\":{},\"root\":{root},\"shade\":{shade},\"from\":{},\"parent\":{},\"people\":{},\"adults\":{},\"hungry\":{hungry},\"peak\":{},\"chief\":{},\"since\":{},\"cohesion\":{:.2},\"warbands\":{},\"warriors\":{warriors},\"warchief\":{warchief},\"guilds\":{houses},\"coin\":{coin:.0},\"slaves\":{slaves},\"indentured\":{indentured},\"concubines\":{concubines}{staff},\"horses\":{horses},\"chariots\":{chariots},\"hierarchy\":{},\"order\":{},\"noble_houses\":{nobles},\"tongue\":{},\"tongues\":{tongues},\"faith\":{},{cult}\"chiefdom\":{},\"era\":{},\"law\":{},\"clerks\":{},\"scrolls\":{},\"peace\":{},\"counted\":{},\"war\":{},\"ships\":{},\"cloth\":{},\"nomads\":{},\"trees\":{},\"dug\":{},\"homes\":{},\"surplus\":{:.1},\"smiths\":{},\"fighters\":{},\"gini\":{gini:.2},\"priests\":{},\"monuments\":{monuments},\"taboo\":{},\"tenets\":{},\"scribes\":{},\"records\":{records:.2},\"titled\":{},\"untitled\":{},\"ways\":{},\"knows\":{},\"customs\":{},\"known_for\":{},\"relations\":{relations},\"villages\":{},\"towns\":{},\"filth\":{filth:.0},\"sanitation\":{sanitation:.0},\"camps\":{},\"markets\":{},\"roads\":{},\"hideout\":{},\"arms\":{},\"tools\":{},\"shady\":{},\"inns\":{},\"tolls\":{:.1}{}{},{}{polity}\"work\":{},\"resources\":{}}}",
        t.id,
        t.outcast.is_some(),
        // The tribe it pays tribute to, since when, and the food sent so far.
        t.pays_to.map_or_else(|| "null".into(), |b| format!("[{},{},{:.0}]", b.to, b.since, b.paid)),
        if t.outcast.is_some() { text("Outcasts") } else { text(&t.name) },
        or_null(branch.map(|b| b.founded)),
        t.outcast.map(|o| o.from).or(branch.and_then(|b| b.parent)).and_then(|p| world.lineage.iter().find(|b| b.id == p)).map_or_else(|| "null".into(), |b| text(&b.name)),
        people.len(),
        adults.len(),
        branch.map_or(people.len(), |b| b.peak.max(people.len())),
        t.chief.map_or_else(|| "null".into(), |c| text(&epithets::called(world, c, world.month))),
        t.chief_since,
        t.cohesion,
        bands.len(),
        or_null(held_rank.map(|h| format!("{h:.2}"))),
        or_null(order.map(text)),
        text(tongue),
        // Its faith, as `[id, who first held it]`, for the map of faiths.
        or_null(info.map(|i| format!("[{},{}]", i.id, text(world.lineage.iter().find(|b| b.id == i.tribe).map_or("outcasts", |b| &b.name))))),
        t.chiefdom,
        or_null((world.cfg.tech_eras && t.outcast.is_none()).then(|| text(t.era.name()))),
        // Who had the law written down, and when.
        or_null(t.arts.law.map(|l| format!("[{},{}]", text(&epithets::called(world, l.by, world.month)), l.since))),
        t.arts.clerks,
        // Crafts described in its library, and where that is; whom it has sworn peace with, since
        // when; and when it was last counted, and how many there were.
        or_null(scrolls.map(|(cell, crafts)| format!("[{cell},{crafts}]"))),
        list(sworn, |(them, since)| format!("[{them},{since}]")),
        or_null(t.annals.counted.map(|(at, n)| format!("[{at},{n}]"))),
        // Bows of horn, suits of bronze and mail, and whether it has cavalry and engines.
        or_null(arms::on(world).then(|| {
            let held = |a: Artifact| people.iter().map(|s| s.goods[a as usize] as u32).sum::<u32>();
            format!("[{},{},{},{},{}]", held(Artifact::CompositeBow), held(Artifact::BronzeArmor), held(Artifact::Mail), t.arsenal.cavalry as u8, t.arsenal.engines as u8)
        })),
        or_null(ships::on(world).then(|| ships::of(world, Some(t.id))).map(|n| format!("[{},{},{}]", n[0], n[1], n[2]))),
        or_null(cloth::on(world).then(|| cloth::of(world, std::iter::once(t))).map(|(share, fine)| format!("[{:.0},{fine}]", 100.0 * share))),
        or_null(nomads::on(world).then_some(t.nomads as u8)),
        or_null(better_farming::on(world).then(|| better_farming::of(world, std::iter::once(t)).orchards).map(|n| format!("{n:.0}"))),
        or_null(earthworks::on(world).then(|| earthworks::of(world, t.cells.iter().copied())).map(|[_, watered, _, levelled]| format!("[{watered:.0},{levelled:.0}]"))),
        or_null(homes::on(world).then(|| homes::of_tribe(world, t)).map(|(n, great)| format!("[{},{},{},{great}]", n[0], n[1], n[2]))),
        t.surplus,
        doing(Role::Smith),
        doing(Role::Fighter),
        doing(Role::Priest),
        or_null(info.map(|i| text(i.taboo.name()))),
        or_null(tenets.map(|s| text(&s))),
        doing(Role::Scribe),
        plots(true),
        plots(false),
        list(ways, |n| n.to_string()),
        list(known, |k| text(k.name())),
        list(t.customs.into_iter().take(if world.cfg.hierarchy { culture::COUNT } else { HIERARCHY }), |c| format!("{c:.2}")),
        text(&distinct::in_words(distinct::known_for(world, t).into_iter())),
        settlements(Tier::Village),
        settlements(Tier::Town),
        camps(world, t),
        shown_markets(world).iter().filter(|m| world.land.owner[m.cell] == t.id).count(),
        shown_roads(world).filter(|&(c, _)| world.land.owner[c] == t.id).count(),
        or_null(shown_hideout(world, t).map(|h| format!("[{},{:.0},{},{}]", h.cell, h.takings, h.ambushes, h.tolls))),
        // Weapons people hold, as `[copper, bronze, iron, steel]`.
        list(steel::METALS.iter().filter(|_| steel::on(world)), |&m| people.iter().map(|s| s.goods[m as usize] as u32).sum::<u32>().to_string()),
        // Metal tools, the worst first, as `[metal, sets]` for those there are any of.
        list(tools::TIERS.iter().zip(tools::count(people.iter().copied())).filter(|x| tools::on(world) && x.1 > 0), |(tier, n)| format!("[{},{n}]", text(tier.name))),
        // Houses for games, people who sell their company, and those held for a ransom.
        shady,
        // Taverns, those who owe their keepers, and how much, in months of food.
        inns(world, t),
        // What the chief takes in tolls in a year.
        tolls::yearly(world, t.id),
        // Feasts given, horses kept for show, and who gave the last (see `patronage`).
        patronage::shown(world, &t.members),
        // Voyages, raids and hunts that people staked coin on lately (see `ventures`).
        ventures::shown(world, t.id),
        fine_things(world, t, &people),
        // Heads by work and standing (see `demography`).
        crate::demography::shown(world, t),
        // Ore and salt put by, by the tribe or by its people, as `[copper, tin, iron, silver, salt]`.
        list(crate::mining::stock(world, t).iter().filter(|_| world.cfg.mining), |r| format!("{r:.1}"))
    )
}

/// How a tribe shares food by custom, and its camp granaries as `[parcel, months of food,
/// who keeps the key]`, by parcel. The parcel is -1 where nobody camps anywhere in particular.
/// There is nothing to tell where whole followings eat from one store.
fn common_food(world: &World, t: &Tribe) -> String {
    if !world.cfg.household_stores {
        return String::new();
    }
    let granaries = list(&t.granaries, |(&cell, g)| {
        let site = if cell < world.land.len() { cell.to_string() } else { "-1".into() };
        format!("[{site},{:.1},{}]", g.food, text(&world.sim(g.keeper).name))
    });
    format!("\"sharing\":{},\"granaries\":{granaries},", text(t.sharing.name()))
}

/// Taverns in a tribe, as `[houses, people who owe their keepers, months of food owed]`.
fn inns(world: &World, t: &Tribe) -> String {
    let houses = world.houses.iter().filter(|h| h.closed.is_none() && h.tribe == t.id && h.trade == vice::Trade::Tavern).count();
    let tabs: Vec<&crate::tabs::Tab> = world.tabs.iter().filter(|x| world.sim(x.keeper).tribe == t.id).collect();
    format!("[{houses},{},{:.0}]", tabs.len(), tabs.iter().map(|x| x.owed).fold(0.0f32, |a, b| a + b))
}

/// The horses these people keep and the chariots they have, none where horses
/// are not to be had.
fn stables<'a>(world: &World, people: impl Iterator<Item = &'a Sim>) -> (u32, u32) {
    let (horses, chariots) = people.filter(|_| world.cfg.horses).fold((0.0, 0), |(h, c), s| {
        (h + s.herd[herds::HORSES], c + s.goods[Artifact::Chariot as usize] as u32)
    });
    (horses as u32, chariots)
}

/// The camps with chariots, as `[parcel, tribe, chariots]`.
fn chariot_camps(world: &World) -> String {
    let all = world.tribes.iter().flat_map(|t| {
        let at = homes(world, t).into_iter().map(move |(cell, people)| (cell, t.id, stables(world, people.into_iter()).1));
        at.filter(|&(_, _, chariots)| chariots > 0)
    });
    list(all, |(cell, tribe, chariots)| format!("[{cell},{tribe},{chariots}]"))
}

/// The noble houses there are now.
fn shown_houses(world: &World) -> impl Iterator<Item = &NobleHouse> {
    let all = world.noble_houses.iter().filter(|_| world.cfg.hierarchy);
    all.filter(|h| h.ended.is_none())
}

/// Each noble house as `[id, name, tribe, head, members, horses, chariots,
/// chiefs, parcel of the head's camp]`.
fn noble_houses(world: &World) -> String {
    list(shown_houses(world), |h| {
        let head = world.sim(h.head);
        let cell = if head.camp < world.land.len() { head.camp.to_string() } else { "-1".into() };
        // The parcels it holds of the ruler, what it has against them, and whether it is their own.
        let land = if crate::peerage::on(world) {
            let rules = world.tribes.iter().any(|t| t.chief.is_some_and(|c| h.members.contains(&c)));
            format!(",{},{:.2},{rules}", list(&h.lands, |c| c.to_string()), h.slight)
        } else {
            String::new()
        };
        format!(
            "[{},{},{},{},{},{},{},{},{cell}{land}]",
            h.id,
            text(&h.name),
            h.tribe,
            text(&head.name),
            h.members.len(),
            h.horses,
            h.chariots,
            h.chiefs
        )
    })
}

/// The deposits as `[parcel, kind (as `Deposit` is numbered), opened, exhausted,
/// % of the reserves left, miners, bound, in rock, depth in metres]`.
fn mines(world: &World) -> String {
    if !world.cfg.mining || world.land.mines.is_empty() {
        return "[]".into();
    }
    list(world.land.mines.iter(), |m| {
        // Rounded up, so that only an empty one reads as empty.
        let left = (100.0 * m.reserves / m.initial.max(f32::EPSILON)).ceil().clamp(0.0, 100.0);
        format!(
            "[{},{},{},{},{left:.0},{},{},{},{:.1}]",
            m.cell, m.kind as u8, m.opened.is_some() as u8, m.exhausted as u8, m.miners, m.slaves, m.rock as u8, m.depth
        )
    })
}

/// Share of what grows on each parcel that drought takes this year, if there is one
/// anywhere, what a dim sun takes everywhere, and what struck lately as `[kind, month,
/// how hard, parcels]`.
fn disasters(world: &World) -> String {
    let dry = 0..if world.skies.droughts.is_empty() { 0 } else { world.land.len() };
    format!(
        "\"drought\":{},\"dim\":{:.2},\"disasters\":{}",
        list(dry, |c| format!("{:.2}", crate::disasters::dryness(world, c))),
        world.land.dim,
        list(&world.skies.events, |e| format!("[{},{},{:.2},{}]", e.kind as u8, e.month, e.strength, list(&e.cells, |c| c.to_string())))
    )
}

/// The parcels trodden into a track or a road, and how worn each is.
fn shown_roads(world: &World) -> impl Iterator<Item = (usize, f32)> + '_ {
    let all = world.land.road.iter().copied().enumerate().filter(|_| world.cfg.trade);
    all.filter(|&(_, wear)| wear >= land::TRACK)
}

fn shown_markets(world: &World) -> &[trade::Market] {
    if world.cfg.trade { &world.markets } else { &[] }
}

/// Where a band hides, if it lives off the roads and has anyone left.
fn shown_hideout<'a>(world: &World, t: &'a Tribe) -> Option<&'a Hideout> {
    t.hideout.as_ref().filter(|_| world.cfg.bandits && !t.members.is_empty())
}

/// Roads as `[parcel, kind (1 track, 2 road, 3 paved with stone), wear]`.
fn roads(world: &World) -> String {
    list(shown_roads(world), |(c, wear)| format!("[{c},{},{wear:.2}]", 1 + (wear >= land::ROAD) as u8 + (world.land.paved[c] >= 1.0) as u8))
}

/// This month's journeys, a step each, as `[from, to, cargo, tribe, trips, value]`, and the
/// hull after that if anyone went by ship.
fn routes(world: &World) -> String {
    let all = world.recent_routes.iter().filter(|_| world.cfg.trade);
    list(all, |r| {
        let hull = r.hull.map_or(String::new(), |h| format!(",{}", h as u8));
        format!("[{},{},{},{},{},{:.1}{hull}]", r.from, r.to, r.cargo as u8, r.tribe, r.trips, r.value)
    })
}

/// Ships as `[parcel, tribe, sailing boats, merchantmen, galleys, on the stocks]`, for each place
/// where a tribe has any.
fn fleet(world: &World) -> String {
    let mut ports: std::collections::BTreeMap<(usize, u32), [u32; ships::HULLS + 1]> = Default::default();
    for s in &world.ships {
        ports.entry((s.home, s.tribe)).or_default()[if s.floats() { s.hull as usize } else { ships::HULLS }] += 1;
    }
    list(ports, |((home, tribe), [sails, traders, galleys, building])| format!("[{home},{tribe},{sails},{traders},{galleys},{building}]"))
}

/// This month's markets as `[parcel, tribe, people, deals, food]`.
fn markets(world: &World) -> String {
    list(shown_markets(world), |m| format!("[{},{},{},{},{:.1}]", m.cell, m.tribe, m.people, m.deals, m.food))
}

/// The bands that live off the roads, as `[tribe, name, leader, parcel, size,
/// takings, ambushes, tolls, sheltered by a boss]`.
fn hideouts(world: &World) -> String {
    let all = world.tribes.iter().enumerate().filter_map(|(i, t)| Some((i, t, shown_hideout(world, t)?)));
    list(all, |(i, t, h)| {
        let name = if t.outcast.is_some() { text("Outcasts") } else { text(&t.name) };
        let leader = outcasts::head(world, i).map(|id| text(&world.sim(id).name));
        let size = world.tribe_population(t).count();
        let sheltered = h.shelter_boss.is_some();
        format!("[{},{name},{},{},{size},{:.0},{},{},{sheltered}]", t.id, or_null(leader), h.cell, h.takings, h.ambushes, h.tolls)
    })
}

/// Travellers stopped on the road lately, as `[month, parcel, band, victims,
/// toll, bandits won, food, deaths]`.
fn ambushes(world: &World) -> String {
    // A band may be gone since; an outcast band never had a name of its own.
    let called = |id: u32| {
        let name = world.lineage.iter().find(|b| b.id == id).map_or("Outcasts", |b| &b.name);
        text(name)
    };
    let all = world.recent_ambushes.iter().filter(|_| world.cfg.bandits);
    list(all, |&AmbushEvent { month, cell, band, victim, toll, won, food, deaths }| {
        format!("[{month},{cell},{},{},{toll},{won},{food:.1},{deaths}]", called(band), called(victim))
    })
}

/// The tongues some of a tribe's people speak besides its own, as `[family, %]`,
/// the most spoken first.
fn minority_tongues(world: &World, own: usize, people: &[&Sim]) -> String {
    let mut n = vec![0; world.dialects.len()];
    for s in people.iter().filter(|_| world.cfg.tongues) {
        n[s.tongue as usize] += 1;
    }
    let mut others: Vec<(usize, usize)> = n.into_iter().enumerate().filter(|&(f, n)| f != own && n > 0).collect();
    others.sort_by_key(|&(_, n)| std::cmp::Reverse(n));
    // Even a single speaker in a large tribe is not nobody.
    list(others, |(f, n)| {
        let share = (100.0 * n as f32 / people.len() as f32).round().max(1.0);
        format!("[{},{share:.0}]", text(world.tongue_name(f)))
    })
}

/// The monuments there are to see, by parcel: those of which enough stands.
fn shown_monuments(world: &World) -> impl Iterator<Item = (usize, Monument)> + '_ {
    let all = world.land.monument.iter().enumerate().filter(|_| world.cfg.belief);
    all.filter_map(|(c, m)| Some((c, (*m)?))).filter(|(_, m)| m.progress >= 0.05)
}

/// The gangs at work: who leads each, who works for them and who pays them,
/// people as `[name, parcel of their camp]`, and the last theft they were sent
/// on as `[month, from, at, food, caught]`.
fn gangs(world: &World) -> String {
    let lives = |id: SimId| world.sim(id).alive;
    let who = |id: SimId| {
        let s = world.sim(id);
        format!("[{},{}]", text(&s.name), if s.camp < world.land.len() { s.camp.to_string() } else { "-1".into() })
    };
    let mut paying: BTreeMap<usize, Vec<SimId>> = BTreeMap::new();
    for s in world.population() {
        if let Some(c) = s.protector {
            paying.entry(c as usize).or_default().push(s.id);
        }
    }
    let at_work = world.crews.iter().enumerate().filter(|(_, c)| c.run && c.ended.is_none() && lives(c.leader)).filter_map(|(i, c)| {
        let home = world.tribes.iter().find(|t| t.members.contains(&c.leader))?;
        let men: Vec<SimId> = c.members.iter().copied().filter(|&m| m != c.leader && lives(m)).collect();
        (!men.is_empty()).then_some((i, c, home, men))
    });
    list(at_work, |(i, c, home, men)| {
        let last = c.last.filter(|j| j.from < world.land.len() && j.at < world.land.len());
        format!(
            "{{\"id\":{i},\"tribe\":{},\"boss\":{},\"chief\":{},\"men\":{},\"payers\":{},\"since\":{},\"bosses\":{},\"stolen\":{:.0},\"dues\":{:.0},\"last\":{}}}",
            home.id,
            who(c.leader),
            home.chief == Some(c.leader),
            list(men, who),
            list(paying.get(&i).cloned().unwrap_or_default(), who),
            c.founded,
            c.bosses,
            c.takings,
            c.dues,
            or_null(last.map(|j| format!("[{},{},{},{:.0},{}]", j.month, j.from, j.at, j.food, j.caught as u8)))
        )
    })
}

/// The warbands there are to see: those still going, under a living captain.
fn shown_warbands(world: &World) -> impl Iterator<Item = &Warband> {
    let all = world.warbands.iter().filter(|_| world.cfg.warbands);
    all.filter(|b| b.ended.is_none() && world.sim(b.captain).alive)
}

/// The living people in a warband, its captain included.
fn sworn(world: &World, band: &Warband) -> usize {
    band.members.iter().filter(|&&m| world.sim(m).alive).count()
}

/// Each warband as `[captain, tribe, parcel of the captain's camp, size,
/// cohesion %, raids, battles won, led by the chief]`.
fn war_bands(world: &World) -> String {
    let at_home = shown_warbands(world).filter_map(|b| Some((b, world.tribes.iter().find(|t| t.members.contains(&b.captain))?)));
    list(at_home, |(b, home)| {
        let captain = world.sim(b.captain);
        let cell = if captain.camp < world.land.len() { captain.camp.to_string() } else { "-1".into() };
        format!(
            "[{},{},{cell},{},{:.0},{},{},{}]",
            text(&captain.name),
            home.id,
            sworn(world, b),
            100.0 * b.cohesion,
            b.raids,
            b.battles_won,
            home.chief == Some(b.captain)
        )
    })
}

/// The guilds, orders and merchant houses there are now, with their numbers.
fn shown_guilds(world: &World) -> impl Iterator<Item = (usize, &Guild)> {
    let all = world.guilds.iter().enumerate().filter(|_| guilds::on(world));
    all.filter(|(_, g)| g.ended.is_none())
}

/// Each guild as `[id, kind (0 craft, 1 scribal, 2 merchant, 3 slavers), master, tribe,
/// parcel of the master's camp, size, coffer, deals, profit]` (and hoarded grain when any).
fn guild_list(world: &World) -> String {
    list(shown_guilds(world), |(i, g)| {
        let kind = match g.kind {
            GuildKind::Craft => 0,
            GuildKind::Scribal => 1,
            GuildKind::Merchant => 2,
            GuildKind::Slaver => 3,
        };
        let cell = if g.cell < world.land.len() { g.cell.to_string() } else { "-1".into() };
        let master = text(&world.sim(g.master).name);
        let hoard = if speculation::on(world) { speculation::hoard(world, i) } else { 0.0 };
        let grain = if hoard >= 0.05 { format!(",{hoard:.1}") } else { String::new() };
        format!("[{i},{kind},{master},{},{cell},{},{:.1},{},{:.1}{grain}]", g.tribe, g.members.len(), world.coins(g.coffer), g.deals, world.coins(g.profit))
    })
}

/// What things go for at each market, next to the usual, as `[parcel, grain,
/// goods, slaves]`, what a coin buys, what is dearest and cheapest there
/// (see `market`), and any hoarded grain (see `speculation`). Only coins make them differ, so a market is left out unless
/// its people or their neighbours know them, or a cap is in force there.
fn prices(world: &World) -> String {
    let coined = |t: usize| guilds::tribe_has_coinage(world, &world.tribes[t]);
    let reckons = |cell: usize| {
        let here = world.markets.iter().filter(|m| m.cell == cell).filter_map(|m| world.tribe_index(m.tribe));
        here.into_iter().any(|t| coined(t) || intertribal::neighbours_of(world, t).into_iter().any(coined))
    };
    let all = world.prices.iter().filter(|&(&c, _)| guilds::on(world) && (reckons(c) || pricefix::cap(world, c).is_some()));
    let tail = |c: usize, p: &trade::Prices| {
        let hoarded = if speculation::on(world) { speculation::hoarded_at(world, c) } else { 0.0 };
        let has_hoard = hoarded >= 0.05;
        let cap = pricefix::cap(world, c).map(|cap| cap * p.coin);
        let has_cap = cap.is_some();
        let worth = if coin::dear(world) {
            format!(",{:.2}", p.coin)
        } else if market::on(world) || has_hoard || has_cap {
            ",0".into()
        } else {
            String::new()
        };
        let wares = if market::on(world) {
            let [dear, cheap] = market::extremes(world, c);
            let told = |all: Vec<(usize, f32)>| all.iter().map(|&(k, r)| format!("{} {r:.1}×", market::name(k))).collect::<Vec<_>>().join(", ");
            format!(",\"{}\",\"{}\"", told(dear), told(cheap))
        } else if has_hoard || has_cap {
            ",\"\",\"\"".into()
        } else {
            String::new()
        };
        let grain = if has_hoard {
            format!(",{hoarded:.1}")
        } else if has_cap {
            ",0".into()
        } else {
            String::new()
        };
        let cap_str = cap.map_or_else(String::new, |v| format!(",{v:.2}"));
        format!("{worth}{wares}{grain}{cap_str}")
    };
    list(all, |(&c, p)| format!("[{c},{:.2},{:.2},{:.2}{}]", p.grain, p.goods, p.slave, tail(c, p)))
}

/// What a safe loan costs in a year at each market whose people know coins, in the hundred, as
/// `,"interest":[[parcel, rate]]`, and nothing at all where loans have no price.
fn loans(world: &World) -> String {
    if !interest::on(world) {
        return String::new();
    }
    let coined = |cell: usize| world.markets.iter().any(|m| m.cell == cell && world.tribe_index(m.tribe).is_some_and(|t| guilds::tribe_has_coinage(world, &world.tribes[t])));
    format!(",\"interest\":{}", list(world.credit.rates.iter().filter(|&(&c, _)| coined(c)), |(c, r)| format!("[{c},{:.0}]", 100.0 * r)))
}

/// Who in a tribe has fine things, as `"luxury":[people, what those are worth, which, what its land
/// is known for],`, and nothing at all where there are none to be had (see `luxury`).
fn fine_things(world: &World, t: &Tribe, people: &[&Sim]) -> String {
    if !luxury::on(world) {
        return String::new();
    }
    let told = |all: Vec<Luxury>| text(&all.iter().map(|k| k.name()).collect::<Vec<_>>().join(", "));
    let (holders, worth, most) = luxury::of(world, people.iter().copied());
    format!("\"luxury\":[{holders},{worth:.0},{},{}],", told(most), told(luxury::found_on(world, t.cells.iter().copied())))
}

/// The parcels where fine things come from, as `,"fine":[[parcel, which]]`.
fn fine_country(world: &World) -> String {
    if !luxury::on(world) {
        return String::new();
    }
    let there = |c: usize| luxury::found_on(world, std::iter::once(c)).iter().map(|k| k.name()).collect::<Vec<_>>().join(", ");
    let known = (0..world.land.len()).map(|c| (c, there(c))).filter(|x| !x.1.is_empty());
    format!(",\"fine\":{}", list(known, |(c, what)| format!("[{c},{}]", text(&what))))
}

/// The lie of the land, parcel by parcel: whether they are hexes, how wide and
/// large each is, its terrain (as `Terrain` is numbered), the sides a river runs
/// along and those bridged (a bit each, as `Land::side_between` counts them), how
/// far a water mill stands, the towns with an aqueduct, and whether it is on an island, and which are steppe. Plain squares have no
/// terrain to tell of, only their size.
fn geography(world: &World) -> String {
    let land = &world.land;
    let cells = || 0..if world.cfg.terrain { land.len() } else { 0 };
    format!(
        "{}\"hex\":{},\"parcel_meters\":{:.1},\"parcel_km2\":{:.2},\"terrain\":{},\"rivers\":{},\"bridges\":{},\"mills\":{},\"aqueducts\":{},\"islands\":{},\"steppe\":{}",
        crate::starts::shown(world),
        land.hex,
        land.parcel_meters,
        land.parcel_km2(),
        list(cells(), |c| (land.terrain[c] as u8).to_string()),
        list(cells(), |c| land.river_edge[c].to_string()),
        list(cells(), |c| land.bridge_edge[c].to_string()),
        // Cut off, not rounded, so that a mill short of whole never reads as one.
        list(cells(), |c| format!("{:.2}", (land.mill[c] * 100.0).floor() / 100.0)),
        // Only those that carry water.
        list(cells().filter(|&c| land.aqueduct[c] >= 1.0), |c| c.to_string()),
        list(cells(), |c| (land.island[c] as u8).to_string()),
        list(cells().filter(|&c| land.fertility.is_steppe(c)), |c| c.to_string()),
    )
}

/// Who sits at court beside each ruler, as `,"officers":[[tribe, what they are called, who, since]]`.
fn officers(world: &World) -> String {
    let all = crate::honors::officers(world);
    if all.is_empty() {
        return String::new();
    }
    format!(",\"officers\":{}", list(all, |(t, title, id, since)| format!("[{t},{},{},{since}]", text(title), text(&world.sim(id).name))))
}

/// What there is to say in a line of the banks, the poets, those who rule and those who rise, as
/// `,"notes":[line]`, and nothing at all where there is nothing to say.
fn notes(world: &World) -> String {
    let all = [
        crate::banking::shown(world),
        crate::bards::shown(world),
        crate::armies::shown(world),
        crate::generals::shown(world),
        crate::honors::shown(world),
        crate::agrarian::shown(world),
        crate::legitimacy::shown(world),
        crate::alliances::shown(world),
        crate::peasants::shown(world),
        crate::breakdown::shown(world),
        crate::afterlife::shown(world),
        crate::ascetics::shown(world),
    ];
    if all.iter().all(String::is_empty) {
        return String::new();
    }
    format!(",\"notes\":{}", list(all.iter().filter(|n| !n.is_empty()), |n| text(n)))
}

/// The world as it stands, with what was chronicled and the population of each
/// year since those the page already has.
pub fn view(world: &World, events: usize, years: usize) -> String {
    let cells = 0..world.land.len();
    let groves = cells.clone().filter(|&c| world.cfg.belief && world.land.sacred[c].is_some());
    format!(
        "{{\"seed\":{},\"month\":{},\"mark\":\"{:08x}\",\"side\":{},{},\"land\":{},\"warmth\":{},\"season\":{},\"owner\":{},\"plots\":{},\"monuments\":{},\"groves\":{},\"tribes\":{},\"gangs\":{},\"warbands\":{},\"guilds\":{},\"prices\":{}{},\"roads\":{},\"routes\":{},\"markets\":{},\"hideouts\":{},\"ambushes\":{},\"fleet\":{},\"sieges\":{},\"companies\":{},\"afloat\":{},\"rule\":{},\"ties\":{},\"alliances\":{},\"names\":{},\"mines\":{},{},\"noble_houses\":{},\"chariot_camps\":{},\"events\":{},\"years\":{}}}",
        world.seed,
        world.month,
        world.fingerprint(),
        world.land.side,
        geography(world),
        list(world.land.fertility.iter(), |f| format!("{f:.2}")),
        // Empty where one climate does for all.
        list(&world.land.warmth, |w| format!("{w:.0}")),
        list(cells, |c| format!("{:.2}", world.land.season(c, world.month))),
        list(&world.land.owner, |&o| if o == NO_OWNER { "-1".into() } else { o.to_string() }),
        list(&world.land.plots, |p| p.to_string()),
        // A monument as `[parcel, % of it standing]`.
        list(shown_monuments(world), |(c, m)| format!("[{c},{:.0}]", 100.0 * m.progress)),
        list(groves, |c| c.to_string()),
        list(&world.tribes, |t| tribe(world, t)),
        gangs(world),
        war_bands(world),
        guild_list(world),
        prices(world),
        loans(world) + &fine_country(world) + &offmap::shown(world) + &publicworks::shown(world) + &pantheon::shown(world) + &crate::missions::shown(world) + &crate::naval::shown(world) + &crate::academies::shown(world) + &crate::godhood::shown(world) + &crate::living::shown(world) + &officers(world) + &notes(world),
        roads(world),
        routes(world),
        markets(world),
        hideouts(world),
        ambushes(world),
        fleet(world),
        // Towns shut in, as `[parcel, by, against, how many they are, months, whether for the land]`.
        list(&world.sieges, |s| format!("[{},{},{},{},{},{}]", s.cell, s.by, s.on, s.party.len(), world.month - s.since, s.aim == sieges::Aim::Land)),
        // Foreign warbands in service, as `[serves, from, captain, how many, months unpaid]`.
        list(&world.companies, |c| {
            let band = &world.warbands[c.band as usize];
            format!("[{},{},{},{},{}]", c.serves, c.from, text(&world.sim(band.captain).name), band.members.len(), c.unpaid)
        }),
        // Peoples that have taken to the sea.
        list(world.tribes.iter().filter(|t| piracy::adrift(world, t)), |t| t.id.to_string()),
        // How those peoples are ruled that have more than a chief, as `[tribe, in what way, what the ruler
        // is called, where they live, months until their term is up or 0, governors, whose seat they mind]`.
        list(world.tribes.iter().filter(|t| t.state.regime != statecraft::Regime::Chiefs).filter_map(|t| Some((t, t.chief?))), |(t, c)| {
            let left = t.state.until.map_or(0, |m| m.saturating_sub(world.month));
            let minds = t.state.minds.map_or("null".to_string(), |x| text(&world.sim(x).name));
            format!("[{},{},{},{},{left},{},{minds}]", t.id, t.state.regime as u8, text(statecraft::title(world, t.state.regime, c)), world.sim(c).camp as i64, t.state.governors.len())
        }),
        // What ties ruling families together, as `[whether by marriage, tribe, tribe, who, who, since]`.
        list(&world.ties, |t| format!("[{},{},{},{},{},{}]", t.kind == statecraft::Bond::Marriage, t.between[0], t.between[1], text(&world.sim(t.who[0]).name), text(&world.sim(t.who[1]).name), t.since)),
        // Leagues of peoples, as `[those in it, against, since]`.
        list(&world.alliances, |l| format!("[{},{},{}]", list(&l.members, |m| m.to_string()), l.against, l.since)),
        // Those with a name worth telling of, as `[guild or null, who, tribe, their name at home, deals, times caught,
        // complaints written down, messengers scorned, what they passed off, peoples who buy nothing from them, whether they are alive]`.
        list(reputation::notable(world), |(guild, who, tribe, home, n)| {
            let (guild, alive) = (guild.map_or("null".to_string(), |g| g.to_string()), world.sim(who).alive);
            format!("[{guild},{},{tribe},{home:.2},{},{},{},{},{},{},{alive}]", text(&world.sim(who).name), n.deals, n.caught, n.complaints, n.scorned, text(n.wares), n.shunned_by.len())
        }),
        mines(world),
        disasters(world),
        noble_houses(world),
        chariot_camps(world),
        list(world.chronicle.iter().skip(events), |e| {
            let kind = KINDS.iter().position(|&k| k == e.kind).expect("listed");
            // A battle as `[aim, from, at, against, won, fallen]`.
            let battle = e.battle.map(|b| format!("[{},{},{},{},{},{}]", b.aim as u8, b.from, b.at, b.against, b.won as u8, e.fallen.len()));
            format!("[{},{kind},{},{},{},{}]", e.month, e.rank, e.tribe, text(&told(world, crate::crime::hearing::told(world, e), e.month)), or_null(battle))
        }),
        list(world.stats.yearly.iter().skip(years), |y| y.population.to_string()),
    )
}

thread_local! {
    static WORLD: RefCell<Option<World>> = const { RefCell::new(None) };
    static VIEW: RefCell<String> = const { RefCell::new(String::new()) };
    static ASKED: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Begin the usual world of a seed, given in two halves.
#[unsafe(no_mangle)]
pub extern "C" fn live_start(low: u32, high: u32) {
    live_start_with(low, high, 0);
}

/// The same, with `farming` of the founding tribes arriving as farmers.
#[unsafe(no_mangle)]
pub extern "C" fn live_start_with(low: u32, high: u32, farming: u32) {
    live_start_as(low, high, farming, 0);
}

/// The same, with `herding` more of them arriving with herds, after those that farm.
#[unsafe(no_mangle)]
pub extern "C" fn live_start_as(low: u32, high: u32, farming: u32, herding: u32) {
    live_start_in(low, high, farming, herding, 1, 1.0, 0, 0);
}

/// The lands the page offers, small, usual and large, as `(parcels a side, km across, capacity,
/// founding tribes)`: all with parcels of the usual size and as much on each.
const SIZES: [(usize, f32, f32, u32); 3] = [(12, 64.0, 300.0, 2), (18, 96.0, 675.0, 4), (24, 128.0, 1200.0, 4)];

/// The same again, on a land of one of the `SIZES`, with things worked out `pace` times as soon
/// and, if `apocalyptic` isn't 0, far worse disasters. `farming` and `herding` are how many
/// of every four founding tribes arrive so, and `age` the one they come from, where 0 is stone.
#[unsafe(no_mangle)]
pub extern "C" fn live_start_in(low: u32, high: u32, farming: u32, herding: u32, size: u32, pace: f64, apocalyptic: u32, age: u32) {
    let seed = (high as u64) << 32 | low as u64;
    let (grid, across_km, capacity, founding_tribes) = SIZES[size.min(2) as usize];
    let of_four = |n: u32| n.min(4) * founding_tribes / 4;
    let tech_pace = if pace.is_finite() && pace > 0.0 { pace } else { 1.0 };
    let start_era = Era::ALL[(age as usize).min(ERAS - 1)];
    let pastoral_tribes = of_four(herding);
    let farming_tribes = arrivals::farmers(start_era, of_four(farming), pastoral_tribes, founding_tribes);
    let starting_population = arrivals::PEOPLE[start_era as usize];
    let cfg = Config { grid, across_km, capacity, founding_tribes, starting_population, farming_tribes, pastoral_tribes, start_era, tech_pace, apocalyptic: apocalyptic != 0, ..Config::default() };
    WORLD.with(|w| *w.borrow_mut() = Some(World::new(cfg, seed)));
}

/// Begin at a real place instead (see `starts`), by its place in the list there, from 1. The usual world if there is none.
#[unsafe(no_mangle)]
pub extern "C" fn live_start_at(low: u32, high: u32, place: u32, pace: f64, apocalyptic: u32) {
    let Some(start) = starts::nth(place) else { return live_start(low, high) };
    let tech_pace = if pace.is_finite() && pace > 0.0 { pace } else { 1.0 };
    let cfg = start.settle(Config { starting_population: start.founders(), tech_pace, apocalyptic: apocalyptic != 0, ..Config::default() });
    WORLD.with(|w| *w.borrow_mut() = Some(World::new(cfg, (high as u64) << 32 | low as u64)));
}

/// Move on by a number of months, or until nobody is left.
#[unsafe(no_mangle)]
pub extern "C" fn live_run(months: u32) {
    WORLD.with(|w| {
        if let Some(world) = w.borrow_mut().as_mut() {
            for _ in 0..months {
                if world.is_extinct() {
                    break;
                }
                world.step();
                if calls(world) {
                    break;
                }
            }
        }
    });
}

/// Whether a god that somebody plays is being called, or something happened in the life they live, and time should stand still for it.
#[unsafe(no_mangle)]
pub extern "C" fn live_calls() -> u32 {
    WORLD.with(|w| w.borrow().as_ref().is_some_and(calls) as u32)
}

fn calls(world: &World) -> bool {
    world.godhood.as_ref().is_some_and(|g| g.calls) || world.living.as_ref().is_some_and(|l| l.calls)
}

/// Room for the page to write so many bytes in, for `live_act` to read.
#[unsafe(no_mangle)]
pub extern "C" fn live_room(bytes: usize) -> *mut u8 {
    ASKED.with(|a| {
        *a.borrow_mut() = vec![0; bytes];
        a.borrow_mut().as_mut_ptr()
    })
}

/// Do what the page wrote down, an act of god without its month (see `god`), here and now. What
/// `live_text` then holds is why it was refused, and nothing if it wasn't.
#[unsafe(no_mangle)]
pub extern "C" fn live_act() -> usize {
    let asked = ASKED.with(|a| String::from_utf8_lossy(&a.borrow()).into_owned());
    let refused = WORLD.with(|w| w.borrow_mut().as_mut().and_then(|world| do_now(world, &asked).err()));
    hand_over(|_| refused.clone().unwrap_or_default())
}

fn do_now(world: &mut World, act: &str) -> Result<(), String> {
    let command: god::Command = format!("m{} {act}", world.month).parse()?;
    god::ordain(world, &[command]);
    god::between(world);
    world.god.deeds.last().and_then(|d| d.refused.clone()).map_or(Ok(()), Err)
}

/// Write out the camp of whoever is played, for the page to walk about in (see `walk.js`), or `null`.
#[unsafe(no_mangle)]
pub extern "C" fn live_camp() -> usize {
    hand_over(crate::living::scene)
}

/// Write out what somebody in that camp has to say, and what can be done with them, or `null`.
#[unsafe(no_mangle)]
pub extern "C" fn live_meet(who: u32) -> usize {
    hand_over(|w| crate::living::meet(w, who))
}

/// Write out every act of god so far, one to a line, as a saved world has them.
#[unsafe(no_mangle)]
pub extern "C" fn live_acts() -> usize {
    hand_over(|w| w.god.commands().iter().map(|c| format!("act {c}\n")).collect())
}

/// Write out a view for the page to read. Returns its length; `live_text` says where it is.
#[unsafe(no_mangle)]
pub extern "C" fn live_view(events: u32, years: u32) -> usize {
    hand_over(|w| view(w, events as usize, years as usize))
}

/// Write out the whole history so far, as `--chronicle` does, for the page to read in the
/// same way. It is a good deal more than a view, so the page asks only when someone wants it.
#[unsafe(no_mangle)]
pub extern "C" fn live_chronicle() -> usize {
    hand_over(chronicle::data)
}

fn hand_over(tell: impl Fn(&World) -> String) -> usize {
    let text = WORLD.with(|w| w.borrow().as_ref().map_or_else(String::new, tell));
    VIEW.with(|v| {
        *v.borrow_mut() = text;
        v.borrow().len()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn live_text() -> *const u8 {
    VIEW.with(|v| v.borrow().as_ptr())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::names::{self, FAMILY_COUNT};

    #[test]
    fn a_watched_world_runs_like_any_other() {
        let cfg = Config { years: 20, ..Config::default() };
        let mut alone = World::new(cfg, 3);
        alone.run();
        live_start(3, 0);
        let mut seen = 0;
        for _ in 0..240 {
            live_run(1);
            seen += live_view(0, 0);
        }
        let mark = WORLD.with(|w| w.borrow().as_ref().unwrap().fingerprint());
        assert_eq!(mark, alone.fingerprint());
        assert!(seen > 0);
    }

    #[test]
    fn a_view_shows_everyone_and_leaves_no_name_open() {
        let mut w = World::new(Config { years: 30, ..Config::default() }, 3);
        w.run();
        let v = view(&w, 0, 0);
        assert!(!v.contains("{p") && !v.contains("{t") && !w.chronicle.is_empty());
        for t in w.landed() {
            assert!(v.contains(&text(&t.name)));
        }
        assert_eq!(told(&w, "a {p0} of {t0}", w.month), format!("a {} of {}", w.sim(0).name, w.lineage[0].name));
        let late = view(&w, w.chronicle.len(), w.stats.yearly.len());
        assert!(late.contains("\"events\":[]") && late.contains("\"years\":[]"), "only what is new");
    }

    #[test]
    fn the_page_can_read_what_it_is_given() {
        let cfg = Config { grid: 6, across_km: 32.0, capacity: 75.0, farming_tribes: 2, pastoral_tribes: 2, start_era: Era::Bronze, years: 40, ..Config::default() };
        let mut w = World::new(cfg, 23);
        w.run();
        let v = view(&w, 0, 0);
        assert_eq!(json_error(&v), None);
        for about in ["Poets. ", "Generals. ", "Right to rule. "] {
            assert!(v.contains(&format!("\"{about}")), "{about}");
        }
        assert_eq!(json_error(&crate::chronicle::data(&w)), None);
        // With nobody left to speak of, there is nothing to say.
        assert!(!view(&World::new(Config { years: 1, ..Config::bare() }, 3), 0, 0).contains("\"notes\""));
    }

    #[test]
    fn what_is_not_json_is_told_from_what_is() {
        for good in ["{}", "[]", "[1,-0.5,\"a\\\"\\u003c\",null,true,{\"b\":[false]}]", "1e5"] {
            assert_eq!(json_error(good), None, "{good}");
        }
        for bad in ["", "[1,]", "[]<p>Poets.</p>", "{\"a\":[]<p>Poets.</p>,\"b\":1}", "[NaN]", "[inf]", "[.5]", "[01]", "{a:1}", "{\"a\"}", "\"a", "[1 2]", "\"\n\""] {
            assert!(json_error(bad).is_some(), "{bad}");
        }
    }

    /// What is around the first thing in `s` that a browser would not read as JSON, if anything is.
    pub(crate) fn json_error(s: &str) -> Option<String> {
        fn word(b: &[u8], at: &mut usize, w: &[u8]) -> bool {
            let there = b[*at..].starts_with(w);
            *at += if there { w.len() } else { 0 };
            there
        }
        fn digits(b: &[u8], at: &mut usize) -> usize {
            let n = b[*at..].iter().take_while(|c| c.is_ascii_digit()).count();
            *at += n;
            n
        }
        fn string(b: &[u8], at: &mut usize) -> bool {
            if !word(b, at, b"\"") {
                return false;
            }
            while let Some(&c) = b.get(*at) {
                *at += 1;
                match c {
                    b'"' => return true,
                    b'\\' if b.get(*at) == Some(&b'u') => {
                        if !b.get(*at + 1..*at + 5).is_some_and(|h| h.iter().all(u8::is_ascii_hexdigit)) {
                            return false;
                        }
                        *at += 5;
                    }
                    b'\\' if b.get(*at).is_some_and(|e| b"\"\\/bfnrt".contains(e)) => *at += 1,
                    b'\\' | 0..=31 => return false,
                    _ => {}
                }
            }
            false
        }
        fn number(b: &[u8], at: &mut usize) -> bool {
            word(b, at, b"-");
            let from = *at;
            let whole = digits(b, at);
            if whole == 0 || whole > 1 && b[from] == b'0' || word(b, at, b".") && digits(b, at) == 0 {
                return false;
            }
            if word(b, at, b"e") || word(b, at, b"E") {
                let _ = word(b, at, b"-") || word(b, at, b"+");
                return digits(b, at) > 0;
            }
            true
        }
        /// What is between two brackets, with commas in between.
        fn several(b: &[u8], at: &mut usize, end: &[u8], one: fn(&[u8], &mut usize) -> bool) -> bool {
            if word(b, at, end) {
                return true;
            }
            while one(b, at) {
                if !word(b, at, b",") {
                    return word(b, at, end);
                }
            }
            false
        }
        fn value(b: &[u8], at: &mut usize) -> bool {
            match b.get(*at) {
                Some(b'"') => string(b, at),
                Some(b'[') => word(b, at, b"[") && several(b, at, b"]", value),
                Some(b'{') => word(b, at, b"{") && several(b, at, b"}", |b, at| string(b, at) && word(b, at, b":") && value(b, at)),
                Some(b'-' | b'0'..=b'9') => number(b, at),
                _ => word(b, at, b"null") || word(b, at, b"true") || word(b, at, b"false"),
            }
        }
        let (b, mut at) = (s.as_bytes(), 0);
        if value(b, &mut at) && at == b.len() {
            return None;
        }
        Some(String::from_utf8_lossy(&b[at.saturating_sub(80)..(at + 80).min(b.len())]).into_owned())
    }

    #[test]
    fn a_view_tells_of_the_lie_of_the_land_only_with_terrain() {
        for terrain in [true, false] {
            let mut w = World::new(Config { terrain, ..Config::default() }, 3);
            let v = view(&w, 0, 0);
            let (meters, km2) = (w.land.parcel_meters, w.land.parcel_km2());
            let told = format!("\"side\":{},\"hex\":{terrain},\"parcel_meters\":{meters:.1},\"parcel_km2\":{km2:.2},", w.land.side);
            assert!(v.contains(&told), "{v}");
            if terrain {
                let codes = list(&w.land.terrain, |&t| (t as u8).to_string());
                let rivers = list(&w.land.river_edge, |r| r.to_string());
                assert!(w.land.river_edge.iter().any(|&r| r != 0));
                assert!(v.contains(&format!("\"terrain\":{codes},\"rivers\":{rivers},\"bridges\":[0,")), "{v}");
                w.land.mill[0] = 0.999;
                assert!(view(&w, 0, 0).contains("\"mills\":[0.99,"));
            } else {
                assert!(v.contains("\"terrain\":[],\"rivers\":[],\"bridges\":[],\"mills\":[],\"aqueducts\":[],\"islands\":[],"), "{v}");
            }
        }
    }

    #[test]
    fn a_view_tells_of_chiefdoms_and_specialists() {
        let mut w = World::new(Config::default(), 3);
        let ids = w.tribes[0].members.clone();
        let adults: Vec<SimId> = ids.into_iter().filter(|&id| w.sim(id).is_adult()).take(4).collect();
        for (&id, role) in adults[1..].iter().zip([Role::Smith, Role::Fighter, Role::Fighter]) {
            specialists::take_on(&mut w, adults[0], id, role);
        }
        (w.tribes[0].chiefdom, w.tribes[0].surplus) = (true, 3.46);
        let gini = specialists::tribe_gini(&w, &w.tribes[0].members);
        let shown = tribe(&w, &w.tribes[0]);
        assert!(shown.contains(&format!("\"chiefdom\":true,\"era\":\"Stone Age\",\"law\":null,\"clerks\":false,\"scrolls\":null,\"peace\":[],\"counted\":null,\"war\":[0,0,0,0,0],\"ships\":[0,0,0],\"cloth\":[0,0],\"nomads\":0,\"trees\":0,\"dug\":[0,0],\"homes\":[0,0,0,0],\"surplus\":3.5,\"smiths\":1,\"fighters\":2,\"gini\":{gini:.2},")), "{shown}");

        let w = World::new(Config { specialists: false, ..Config::default() }, 3);
        let shown = tribe(&w, &w.tribes[0]);
        assert!(shown.contains("\"chiefdom\":false,\"era\":\"Stone Age\",\"law\":null,\"clerks\":false,\"scrolls\":null,\"peace\":[],\"counted\":null,\"war\":[0,0,0,0,0],\"ships\":[0,0,0],\"cloth\":[0,0],\"nomads\":0,\"trees\":0,\"dug\":[0,0],\"homes\":[0,0,0,0],\"surplus\":0.0,\"smiths\":0,\"fighters\":0,\"gini\":0.00,"), "{shown}");
    }

    #[test]
    fn a_view_tells_of_belief_only_when_there_is_any() {
        for believing in [true, false] {
            let mut w = World::new(Config { belief: believing, ..Config::default() }, 3);
            let (id, faith) = (w.tribes[0].id, w.tribes[0].faith);
            let ids = w.tribes[0].members.clone();
            let adults: Vec<SimId> = ids.into_iter().filter(|&id| w.sim(id).is_adult()).take(2).collect();
            specialists::take_on(&mut w, adults[0], adults[1], Role::Priest);
            w.land.monument.fill(None);
            w.land.sacred.fill(None);
            w.land.owner[..3].fill(id);
            for (c, progress) in [(0, 1.0), (1, 0.456), (2, 0.01)] {
                w.land.monument[c] = Some(Monument { faith, progress, raised: progress >= 1.0 });
            }
            w.land.sacred[2] = Some(faith);
            let (v, shown) = (view(&w, 0, 0), tribe(&w, &w.tribes[0]));
            if believing {
                let info = &w.faiths[faith as usize - 1];
                let (taboo, tenets) = (text(info.taboo.name()), text(&belief::describe_tenets(info)));
                let told = format!("\"priests\":1,\"monuments\":2,\"taboo\":{taboo},\"tenets\":{tenets},");
                assert!(shown.contains(&told), "{shown}");
                assert!(shown.contains(&format!("\"faith\":[{faith},{}],", text(&w.lineage[0].name))), "{shown}");
                assert!(v.contains("\"monuments\":[[0,100],[1,46]],\"groves\":[2],"), "{v}");
            } else {
                assert!(shown.contains("\"monuments\":0,\"taboo\":null,\"tenets\":null,"), "{shown}");
                assert!(shown.contains("\"faith\":null,"), "{shown}");
                assert!(v.contains("\"monuments\":[],\"groves\":[],"), "{v}");
            }
        }
    }

    #[test]
    fn a_view_tells_of_scribes_records_and_titles() {
        for writing in [true, false] {
            let mut w = World::new(Config { writing, farming_tribes: 1, ..Config::default() }, 3);
            let t = w.tribes.iter().position(|t| t.members.iter().any(|&id| !w.sim(id).fields.is_empty())).unwrap();
            let ids = w.tribes[t].members.clone();
            let adults: Vec<SimId> = ids.iter().copied().filter(|&id| w.sim(id).is_adult()).take(2).collect();
            if writing {
                specialists::take_on(&mut w, adults[0], adults[1], Role::Scribe);
            }
            w.tribes[t].records = 0.854;
            let holder = *ids.iter().find(|&&id| !w.sim(id).fields.is_empty()).unwrap();
            let titled = w.sim(holder).fields[0].plots;
            w.sim_mut(holder).fields[0].titled = true;
            let all: u32 = ids.iter().flat_map(|&id| &w.sim(id).fields).map(|f| f.plots).sum();
            let shown = tribe(&w, &w.tribes[t]);
            let told = if writing {
                format!("\"scribes\":1,\"records\":0.85,\"titled\":{titled},\"untitled\":{},\"ways\":", all - titled)
            } else {
                "\"scribes\":0,\"records\":0.00,\"titled\":0,\"untitled\":0,\"ways\":".to_string()
            };
            assert!(titled > 0 && shown.contains(&told), "{shown}");
        }
    }

    #[test]
    fn a_view_tells_of_settlements_only_with_urbanisation() {
        for urbanisation in [true, false] {
            let mut w = World::new(Config { urbanisation, ..Config::default() }, 3);
            let ids = w.tribes[0].members.clone();
            let (town, village) = (0, 1);
            for (i, &id) in ids.iter().enumerate() {
                w.sim_mut(id).camp = if i < 2 { village } else { town };
            }
            (w.land.tier[town], w.land.tier[village]) = (Tier::Town, Tier::Village);
            (w.land.sanitation[town], w.land.sanitation[village]) = (0.854, 0.854);
            (w.land.filth[town], w.land.filth[village]) = (12.4, 12.4);
            let shown = tribe(&w, &w.tribes[0]);
            let (told, ends) = if urbanisation {
                ("\"villages\":1,\"towns\":1,\"filth\":12,\"sanitation\":85,\"camps\":[[0,", [",2,85]", ",1,85]"])
            } else {
                ("\"villages\":0,\"towns\":0,\"filth\":0,\"sanitation\":0,\"camps\":[[0,", [",0,0]", ",0,0]"])
            };
            assert!(shown.contains(told), "{shown}");
            let camps = camps(&w, &w.tribes[0]);
            let (first, second) = camps.split_once("],[").expect("two camps");
            assert!(format!("{first}]").ends_with(ends[0]) && second.strip_suffix(']').unwrap().ends_with(ends[1]), "{camps}");
        }
    }

    #[test]
    fn walls_are_shown_as_far_as_they_can_be_manned() {
        let mut w = World::new(Config::default(), 3);
        for id in w.tribes[0].members.clone() {
            w.sim_mut(id).camp = 0;
        }
        w.land.fort[0] = 2.0;
        for (tier, wall) in [(Tier::Town, "200"), (Tier::Village, "140"), (Tier::Camp, "100")] {
            w.land.tier[0] = tier;
            let shown = camps(&w, &w.tribes[0]);
            assert_eq!(shown.split(',').nth(5), Some(wall), "{shown}");
        }
    }

    #[test]
    fn gangs_are_shown_with_their_people_and_those_who_pay() {
        // Foragers gather no gangs where the trades have to be settled ones.
        // Measured in a world where the month's dead still ate and conception fell a point short.
        let mut w = World::new(Config { years: 80, settled_trades: false, dead_at_rest: false, age_cap: false, even_odds: false, ..Config::default() }, 7);
        let (mut shown, mut paid, mut jobs) = (0, 0, 0);
        for _ in 0..960 {
            w.step();
            let s = gangs(&w);
            shown += s.matches("\"boss\"").count();
            paid += (s.matches("\"payers\":[[").count() > 0) as u32;
            jobs += (s.matches("\"last\":[").count() > 0) as u32;
        }
        assert!(shown > 0 && paid > 0 && jobs > 0, "{shown} {paid} {jobs}");
    }

    #[test]
    fn a_view_tells_of_warbands_only_when_enabled() {
        for enabled in [true, false] {
            let mut w = World::new(Config { warbands: enabled, ..Config::default() }, 3);
            let ids = w.tribes[0].members.clone();
            let adults: Vec<SimId> = ids.into_iter().filter(|&id| w.sim(id).is_adult()).take(3).collect();
            let captain = adults[0];
            let b = warbands::form(&mut w, captain, &adults[1..]);
            (w.warbands[b].cohesion, w.warbands[b].raids, w.warbands[b].battles_won) = (0.456, 2, 1);
            w.sim_mut(captain).camp = 0;
            w.tribes[0].chief = Some(captain);
            let (v, shown) = (view(&w, 0, 0), tribe(&w, &w.tribes[0]));
            if enabled {
                assert!(shown.contains("\"warbands\":1,\"warriors\":3,\"warchief\":true,"), "{shown}");
                let told = format!("\"warbands\":[[{},{},0,3,46,2,1,true]],", text(&w.sim(captain).name), w.tribes[0].id);
                assert!(v.contains(&told), "{v}");
            } else {
                assert!(shown.contains("\"warbands\":0,\"warriors\":0,\"warchief\":false,"), "{shown}");
                assert!(v.contains("\"warbands\":[],"), "{v}");
            }
        }
    }

    #[test]
    fn a_view_tells_of_common_food_only_where_hearths_have_their_own() {
        for household_stores in [true, false] {
            let mut w = World::new(Config { household_stores, ..Config::default() }, 3);
            let keeper = w.tribes[0].members[0];
            w.tribes[0].sharing = crate::politics::Policy::KinFirst;
            for (cell, food) in [(7, 12.34), (2, 5.0), (camp::NO_CAMP, 1.0)] {
                w.tribes[0].granaries.insert(cell, crate::granary::Granary { keeper, food, by_need: false });
            }
            let shown = tribe(&w, &w.tribes[0]);
            let name = text(&w.sim(keeper).name);
            let told = format!("\"sharing\":\"kin-first\",\"granaries\":[[2,5.0,{name}],[7,12.3,{name}],[-1,1.0,{name}]],");
            assert_eq!(shown.contains(&told), household_stores, "{shown}");
            // Without the switch the page reads just what it did before.
            let v = view(&w, 0, 0);
            assert_eq!(v.matches("\"sharing\":").count(), if household_stores { w.tribes.len() } else { 0 });
            assert_eq!(v.matches("\"granaries\":").count(), if household_stores { w.tribes.len() } else { 0 });
        }
    }

    #[test]
    fn a_view_tells_of_guilds_only_when_enabled() {
        for enabled in [true, false] {
            let mut w = World::new(Config { guilds: enabled, small_change: false, ..Config::default() }, 3);
            w.sims.iter_mut().for_each(|s| (s.coin, s.knows) = (0.0, tech::with(&[Tech::Coinage])));
            let (id, ids) = (w.tribes[0].id, w.tribes[0].members.clone());
            let master = ids[0];
            (w.sim_mut(master).coin, w.sim_mut(master).camp) = (4.0, 0);
            w.guilds.push(Guild {
                kind: GuildKind::Merchant,
                master,
                members: ids[..3].to_vec(),
                tribe: id,
                cell: 0,
                coffer: 7.5,
                larder: 0.0,
                founded: 0,
                ended: None,
                peak: 3,
                masters: 1,
                deals: 2,
                profit: 1.25,
                strike_until: 0,
                loans: Vec::new(),
                ring: false,
            });
            w.prices.insert(0, trade::Prices { grain: 1.5, goods: 0.75, slave: 1.0, coin: 1.0 });
            w.markets = vec![trade::Market { cell: 0, tribe: id, people: 9, deals: 0, food: 0.0 }];
            let (v, shown) = (view(&w, 0, 0), tribe(&w, &w.tribes[0]));
            if enabled {
                assert!(shown.contains("\"guilds\":1,\"coin\":12,"), "{shown}");
                let name = text(&w.sim(master).name);
                let told = format!("\"guilds\":[[0,2,{name},{id},0,3,7.5,2,1.2]],\"prices\":[[0,1.50,0.75,1.00,1.00,\"\",\"\"]],");
                assert!(v.contains(&told), "{v}");
                w.cfg.small_change = true;
                let small = view(&w, 0, 0);
                assert!(small.contains("\"guilds\":1,\"coin\":1150,"), "{small}");
                assert!(small.contains(&format!("\"guilds\":[[0,2,{name},{id},0,3,750.0,2,125.0]]")), "{small}");
                w.cfg.small_change = false;
                // When a grain price cap is decreed on that market, it appears after hoarded grain.
                w.land.owner[0] = id;
                w.price_caps.insert(id, pricefix::Decree { by: master, cap: 1.1, cap_usual: 1.1, in_kind: false, since: 0, min_months: 6, calm_months: 0, dry_months: 0, legal_sold: 0.0, chief_sold: 0.0, held_back: 0.0, sly_sold: 0.0, fed_buyers: 0, short_buyers: 0, seizures: 0 });
                assert!(view(&w, 0, 0).contains("\"prices\":[[0,1.50,0.75,1.00,1.00,\"\",\"\",0,1.10]],"));
                w.cfg.price_fixing = false;
                assert!(view(&w, 0, 0).contains("\"prices\":[[0,1.50,0.75,1.00,1.00,\"\",\"\"]],"));
                w.cfg.price_fixing = true;
                w.price_caps.clear();
                assert!(shown.contains("\"coinage\""), "{shown}");
                // Where nobody knows coins there is no price to tell of.
                w.sims.iter_mut().for_each(|s| s.knows = 0);
                assert!(view(&w, 0, 0).contains("\"prices\":[],"));
                // Unless a chief has fixed one there, in whatever people take.
                w.price_caps.insert(id, pricefix::Decree { in_kind: true, cap_usual: 1.1, ..pricefix::tests::decree() });
                assert!(view(&w, 0, 0).contains("\"prices\":[[0,1.50,0.75,1.00,1.00,\"\",\"\",0,1.10]],"));
            } else {
                assert!(shown.contains("\"guilds\":0,\"coin\":0,"), "{shown}");
                assert!(v.contains("\"guilds\":[],\"prices\":[],"), "{v}");
                assert!(!shown.contains("\"coinage\""), "{shown}");
            }
        }
    }

    #[test]
    fn a_view_tells_of_hoards_only_when_speculation_is_on() {
        for enabled in [true, false] {
            let mut w = World::new(Config { guilds: true, speculation: enabled, small_change: false, ..Config::default() }, 3);
            w.sims.iter_mut().for_each(|s| (s.coin, s.knows) = (0.0, tech::with(&[Tech::Coinage])));
            let (id, ids) = (w.tribes[0].id, w.tribes[0].members.clone());
            let master = ids[0];
            w.sim_mut(master).camp = 0;
            w.guilds.push(Guild {
                kind: GuildKind::Merchant,
                master,
                members: ids[..3].to_vec(),
                tribe: id,
                cell: 0,
                coffer: 7.5,
                larder: 0.0,
                founded: 0,
                ended: None,
                peak: 3,
                masters: 1,
                deals: 2,
                profit: 1.25,
                strike_until: 0,
                loans: Vec::new(),
                ring: false,
            });
            w.hoards.push(speculation::Hoard { owner: speculation::Owner::House(0), cell: 0, tribe: id, food: 12.5, paid: 8.0, made: 0.0, hunch: 0.0, windfall: 0.0, told: 0 });
            w.prices.insert(0, trade::Prices { grain: 1.5, goods: 0.75, slave: 1.0, coin: 1.0 });
            w.markets = vec![trade::Market { cell: 0, tribe: id, people: 9, deals: 0, food: 0.0 }];
            let (v, name) = (view(&w, 0, 0), text(&w.sim(master).name));
            if enabled {
                let told = format!("\"guilds\":[[0,2,{name},{id},0,3,7.5,2,1.2,12.5]],\"prices\":[[0,1.50,0.75,1.00,1.00,\"\",\"\",12.5]],");
                assert!(v.contains(&told), "{v}");
            } else {
                let told = format!("\"guilds\":[[0,2,{name},{id},0,3,7.5,2,1.2]],\"prices\":[[0,1.50,0.75,1.00,1.00,\"\",\"\"]],");
                assert!(v.contains(&told), "{v}");
            }
        }
    }

    #[test]
    fn a_view_tells_of_horses_and_nobility_only_when_enabled() {
        for enabled in [true, false] {
            let mut w = World::new(Config { horses: enabled, hierarchy: enabled, great_houses: false, ..Config::default() }, 3);
            let ids = w.tribes[0].members.clone();
            let id = w.tribes[0].id;
            let head = *ids.iter().find(|&&i| w.sim(i).is_adult()).unwrap();
            let skills = tech::with(&[Tech::Horsemanship, Tech::Chariotry]);
            for &i in &ids {
                let s = w.sim_mut(i);
                (s.knows, s.camp, s.herd[herds::HORSES], s.goods[Artifact::Chariot as usize]) = (skills, 0, 0.0, 0);
            }
            (w.sim_mut(head).herd[herds::HORSES], w.sim_mut(head).goods[Artifact::Chariot as usize]) = (18.5, 3);
            w.tribes[0].customs[HIERARCHY] = 0.8;
            w.noble_houses.push(NobleHouse {
                id: 0,
                name: "Ash".into(),
                founder: head,
                head,
                tribe: id,
                founded: 0,
                ended: None,
                members: vec![head],
                horses: 18,
                chariots: 3,
                chiefs: 2,
                peak: 1,
                lands: Vec::new(),
                slight: 0.0,
            });
            let (v, shown) = (view(&w, 0, 0), tribe(&w, &w.tribes[0]));
            let knows = shown.contains("\"horsemanship\"") && shown.contains("\"chariotry\"");
            assert_eq!(knows, enabled, "{shown}");
            let customs = shown.split_once("\"customs\":[").unwrap().1.split_once(']').unwrap().0;
            assert_eq!(customs.split(',').count(), if enabled { culture::COUNT } else { HIERARCHY }, "{shown}");
            if enabled {
                assert!(shown.contains("\"horses\":18,\"chariots\":3,\"hierarchy\":0.80,\"order\":\"aristocratic\",\"noble_houses\":1,"), "{shown}");
                let told = format!("\"noble_houses\":[[0,\"Ash\",{id},{},1,18,3,2,0]],\"chariot_camps\":[[0,{id},3]],", text(&w.sim(head).name));
                assert!(v.contains(&told), "{v}");
            } else {
                assert!(shown.contains("\"horses\":0,\"chariots\":0,\"hierarchy\":null,\"order\":null,\"noble_houses\":0,"), "{shown}");
                assert!(v.contains("\"noble_houses\":[],\"chariot_camps\":[],"), "{v}");
            }
        }
    }

    #[test]
    fn a_view_tells_of_trade_and_bandits_only_when_enabled() {
        for enabled in [true, false] {
            let mut w = World::new(Config { trade: enabled, bandits: enabled, ..Config::default() }, 3);
            let (id, month) = (w.tribes[0].id, w.month);
            w.land.road.fill(0.0);
            w.land.owner[..2].fill(id);
            (w.land.road[0], w.land.road[1]) = (0.2, 0.9);
            w.recent_routes = vec![trade::RouteSegment { from: 0, to: 1, cargo: trade::Cargo::Gift, tribe: id, trips: 2, value: 3.0, hull: None }];
            w.markets = vec![trade::Market { cell: 1, tribe: id, people: 9, deals: 4, food: 2.5 }];
            w.tribes[0].hideout = Some(Hideout { cell: 1, takings: 7.4, ambushes: 2, tolls: 3, ..Hideout::default() });
            let ambush = AmbushEvent { month, cell: 1, band: id, victim: id, toll: false, won: true, food: 1.5, deaths: 1 };
            w.recent_ambushes = vec![ambush];
            let (v, shown) = (view(&w, 0, 0), tribe(&w, &w.tribes[0]));
            let name = text(&w.tribes[0].name);
            if enabled {
                let size = w.tribe_population(&w.tribes[0]).count();
                let leader = or_null(outcasts::head(&w, 0).map(|s| text(&w.sim(s).name)));
                assert!(shown.contains(",\"markets\":1,\"roads\":2,\"hideout\":[1,7,2,3],"), "{shown}");
                let told = format!(
                    "\"roads\":[[0,1,0.20],[1,2,0.90]],\"routes\":[[0,1,1,{id},2,3.0]],\"markets\":[[1,{id},9,4,2.5]],\"hideouts\":[[{id},{name},{leader},1,{size},7,2,3,false]],\"ambushes\":[[{month},1,{name},{name},false,true,1.5,1]],"
                );
                assert!(v.contains(&told), "{v}");
            } else {
                assert!(shown.contains(",\"markets\":0,\"roads\":0,\"hideout\":null,"), "{shown}");
                assert!(v.contains("\"roads\":[],\"routes\":[],\"markets\":[],\"hideouts\":[],\"ambushes\":[],"), "{v}");
            }
        }
    }

    #[test]
    fn a_view_shows_droughts_and_what_struck_lately() {
        use crate::disasters::{Drought, Event, Kind};
        let mut w = World::new(Config::default(), 3);
        w.skies = Default::default();
        assert!(view(&w, 0, 0).contains("\"drought\":[],\"dim\":0.00,\"disasters\":[],"));
        w.skies.droughts.push(Drought { centre: 0, radius: 2.0, depth: 0.5, since: 0, until: 60, year: 1.0, caught: Vec::new() });
        w.skies.events.push(Event { kind: Kind::Quake, month: 3, cells: vec![4, 5], strength: 0.5 });
        w.land.dim = 0.25;
        let v = view(&w, 0, 0);
        assert!(v.contains("\"drought\":[0.50,0.3") && v.contains("\"dim\":0.25,\"disasters\":[[4,3,0.50,[4,5]]],"), "{v}");
        w.skies.events = [Kind::Volcano, Kind::Tsunami].map(|kind| Event { kind, month: 4, cells: vec![7, 6], strength: 1.0 }).to_vec();
        assert!(view(&w, 0, 0).contains("\"disasters\":[[5,4,1.00,[7,6]],[6,4,1.00,[7,6]]],"));
    }

    #[test]
    fn a_view_tells_of_mines_only_when_enabled() {
        for (mining, own_metal) in [(true, false), (true, true), (false, true)] {
            let mut w = World::new(Config { mining, own_metal, ..Config::default() }, 3);
            w.sims.iter_mut().for_each(|s| s.knows = tech::with(&[Tech::Copperworking, Tech::Saltmaking]));
            // On one pile, or in two purses.
            if own_metal {
                let who = [w.tribes[0].members[0], w.tribes[0].members[1]];
                w.sim_mut(who[0]).purse.ore = [1.0, 0.0, 0.0, 0.0, 3.0];
                w.sim_mut(who[1]).purse.ore[0] = 0.26;
            } else {
                w.tribes[0].resources = [1.26, 0.0, 0.0, 0.0, 3.0];
            }
            if let Some(m) = w.land.mines.first_mut() {
                (m.opened, m.reserves, m.depth, m.miners, m.slaves) = (Some(0), m.reserves / 2.0, 4.25, 2, 1);
            }
            let (v, shown) = (view(&w, 0, 0), tribe(&w, &w.tribes[0]));
            let knows = shown.contains("\"copperworking\"") && shown.contains("\"saltmaking\"");
            assert_eq!(knows, mining, "{shown}");
            if mining {
                let m = &w.land.mines[0];
                let told = format!("\"mines\":[[{},{},1,0,50,2,1,{},4.2],", m.cell, m.kind as u8, m.rock as u8);
                assert!(v.contains(&told), "{v}");
                assert!(shown.ends_with(",\"resources\":[1.3,0.0,0.0,0.0,3.0]}"), "{shown}");
            } else {
                assert!(v.contains("\"mines\":[],"), "{v}");
                assert!(shown.ends_with(",\"resources\":[]}"), "{shown}");
            }
        }
    }

    #[test]
    fn a_view_tells_of_arms_and_steel_only_when_enabled() {
        for enabled in [true, false] {
            let mut w = World::new(Config { steel: enabled, ..Config::default() }, 3);
            let id = w.tribes[0].members[0];
            w.sims.iter_mut().for_each(|s| s.knows = tech::with(&[Tech::Steelworking]));
            w.sim_mut(id).goods[Artifact::IronWeapon as usize] = 2;
            w.sim_mut(id).goods[Artifact::SteelWeapon as usize] = 1;
            let shown = tribe(&w, &w.tribes[0]);
            assert_eq!(shown.contains("\"steelworking\""), enabled, "{shown}");
            assert!(shown.contains(if enabled { ",\"arms\":[0,0,2,1]," } else { ",\"arms\":[]," }), "{shown}");
        }
    }

    #[test]
    fn a_view_tells_of_metal_tools_only_when_enabled() {
        for metal_tools in [true, false] {
            let mut w = World::new(Config { metal_tools, ..Config::default() }, 3);
            let ids = w.tribes[0].members.clone();
            (w.sim_mut(ids[0]).goods[Artifact::CopperTools as usize], w.sim_mut(ids[1]).goods[Artifact::IronTools as usize]) = (2, 1);
            let shown = tribe(&w, &w.tribes[0]);
            let told = if metal_tools { ",\"tools\":[[\"copper\",2],[\"iron\",1]]," } else { ",\"tools\":[]," };
            assert!(shown.contains(told), "{shown}");
        }
    }

    #[test]
    fn a_view_tells_of_bondage_only_when_enabled() {
        for enabled in [true, false] {
            let mut w = World::new(Config { bondage: enabled, ..Config::default() }, 3);
            let ids = w.tribes[0].members.clone();
            let adults: Vec<SimId> = ids.into_iter().filter(|&id| w.sim(id).is_adult()).take(5).collect();
            let holder = adults[0];
            w.sim_mut(crate::household::hearth(&w, holder)).grain = 20.0;
            let kinds = [Kind::Slave, Kind::Slave, Kind::Debt, Kind::Penal];
            for (&id, kind) in adults[1..].iter().zip(kinds) {
                bondage::bind(&mut w, id, holder, kind, 1.0);
            }
            w.sim_mut(adults[1]).concubine_of = Some(holder);
            w.sim_mut(holder).concubines.push(adults[1]);
            let shown = tribe(&w, &w.tribes[0]);
            let told = if enabled {
                "\"slaves\":2,\"indentured\":2,\"concubines\":1,"
            } else {
                "\"slaves\":0,\"indentured\":0,\"concubines\":0,"
            };
            assert!(shown.contains(told), "{shown}");
        }
    }

    #[test]
    fn a_view_tells_of_tongues_only_when_enabled() {
        for enabled in [true, false] {
            let mut w = World::new(Config { tongues: enabled, ..Config::default() }, 3);
            let own = w.tribes[0].language.family;
            let (first, second) = ((own + 1) % FAMILY_COUNT, (own + 2) % FAMILY_COUNT);
            let ids: Vec<SimId> = w.tribe_population(&w.tribes[0]).map(|s| s.id).collect();
            for &id in &ids {
                w.sim_mut(id).tongue = own as u8;
            }
            w.sim_mut(ids[0]).tongue = first as u8;
            for &id in &ids[1..4] {
                w.sim_mut(id).tongue = second as u8;
            }
            let shown = tribe(&w, &w.tribes[0]);
            let told = if enabled {
                let share = |n: usize| (100.0 * n as f32 / ids.len() as f32).round().max(1.0);
                format!(
                    "\"tongue\":{},\"tongues\":[[{},{:.0}],[{},{:.0}]],",
                    text(names::family_name_of(w.cfg.spoken(), own)),
                    text(names::family_name_of(w.cfg.spoken(), second)),
                    share(3),
                    text(names::family_name_of(w.cfg.spoken(), first)),
                    share(1),
                )
            } else {
                "\"tongue\":\"\",\"tongues\":[],".to_string()
            };
            assert!(shown.contains(&told), "{shown}");
        }
    }

    #[test]
    fn battles_are_told_with_where_they_were() {
        let mut w = World::new(Config { years: 80, lifetimes: false, manors: false, ..Config::default() }, 7);
        w.run();
        let battles: Vec<_> = w.chronicle.iter().filter_map(|e| e.battle.map(|b| (e.tribe, b))).collect();
        assert!(!battles.is_empty());
        for (tribe, b) in &battles {
            assert!(b.from < w.land.len() && b.at < w.land.len() && b.against != *tribe);
        }
        let (tribe, b) = battles[0];
        let shown = format!("[{},{},{},{},{},", b.aim as u8, b.from, b.at, b.against, b.won as u8);
        assert!(view(&w, 0, 0).contains(&shown), "{tribe}: {shown}");
    }

    #[test]
    fn a_world_can_start_with_fields() {
        for (farming, fields) in [(0, false), (2, true)] {
            live_start_with(7, 0, farming);
            let (month, plots) = WORLD.with(|w| {
                let w = w.borrow();
                let w = w.as_ref().unwrap();
                (w.month, w.land.plots.iter().any(|&p| p > 0))
            });
            assert_eq!((month, plots), (0, fields), "{farming} farming tribes");
        }
    }

    #[test]
    fn a_world_can_start_with_herds() {
        for (farming, herding) in [(0, 0), (0, 4), (2, 2)] {
            live_start_as(7, 0, farming, herding);
            let (herds, plots) = WORLD.with(|w| {
                let w = w.borrow();
                let w = w.as_ref().unwrap();
                let kept = |t: &Tribe| w.tribe_population(t).any(|s| s.herd[herds::HORSES] < s.herd.iter().sum());
                (w.tribes.iter().filter(|t| kept(t)).count() as u32, w.land.plots.iter().any(|&p| p > 0))
            });
            assert!(herds >= herding && (herding > 0 || herds == 0), "{herds} with herds of {herding}");
            assert_eq!(plots, farming > 0);
        }
    }

    #[test]
    fn a_world_can_be_started_small_large_quick_and_apocalyptic() {
        let started = || WORLD.with(|w| {
            let w = w.borrow();
            let w = w.as_ref().unwrap();
            (w.fingerprint(), w.land.parcel_meters, w.land.len(), w.tribes.len(), w.cfg.farming_tribes, w.cfg.pastoral_tribes, w.cfg.tech_pace, w.cfg.apocalyptic)
        });
        live_start_as(7, 0, 2, 2);
        let as_ever = started();
        live_start_in(7, 0, 2, 2, 1, 1.0, 0, 0);
        assert_eq!(started(), as_ever);
        assert_eq!(as_ever.0, World::new(Config { farming_tribes: 2, pastoral_tribes: 2, ..Config::default() }, 7).fingerprint());
        for (size, parcels, peoples) in [(0, 144, 2), (2, 576, 4)] {
            live_start_in(7, 0, 4, 0, size, 4.0, 1, 0);
            let (_, meters, len, tribes, farming, herding, pace, apocalyptic) = started();
            assert!((meters - as_ever.1).abs() < 1.0, "parcels of {meters} m");
            assert_eq!((len, tribes, farming, herding, pace, apocalyptic), (parcels, peoples, peoples as u32, 0, 4.0, true));
        }
    }

    #[test]
    fn a_running_world_tells_its_history_as_the_command_line_does_and_goes_on_as_before() {
        let mut alone = World::new(Config { years: 10, ..Config::default() }, 3);
        alone.run();
        live_start(3, 0);
        for _ in 0..10 {
            live_run(12);
            assert!(live_chronicle() > 0);
        }
        let told = VIEW.with(|v| v.borrow().clone());
        assert_eq!(told, chronicle::data(&alone));
        assert_eq!(WORLD.with(|w| w.borrow().as_ref().unwrap().fingerprint()), alone.fingerprint());
    }

    #[test]
    fn a_seed_can_be_as_large_as_on_the_command_line() {
        live_start(5, 1);
        assert_eq!(WORLD.with(|w| w.borrow().as_ref().unwrap().seed), (1 << 32) + 5);
    }

    #[test]
    fn a_view_tells_of_a_learned_craft_with_a_single_master() {
        let mut w = World::new(Config::default(), 3);
        w.sims.iter_mut().for_each(|s| s.knows = 0);
        let id = w.tribes[0].members[0];
        w.sim_mut(id).knows = tech::with(&[Tech::Writing, Tech::Nets]);
        let shown = tribe(&w, &w.tribes[0]);
        assert!(shown.contains("\"knows\":[\"writing\"]"), "{shown}");
    }

    #[test]
    fn a_people_shows_its_taverns_and_tolls() {
        use crate::{tabs::Tab, vice::{House, Trade}};
        let mut w = World::new(Config { years: 1, ..Config::default() }, 3);
        let (id, m) = (w.tribes[0].id, w.tribes[0].members.clone());
        assert!(tribe(&w, &w.tribes[0]).contains("\"inns\":[0,0,0],\"tolls\":0.0,"));
        w.houses.push(House { trade: Trade::Tavern, keeper: m[0], tribe: id, cell: 0, opened: 0, closed: None, takings: 0.0, last: 0 });
        w.tabs = vec![Tab { debtor: m[1], keeper: m[0], owed: 2.0, since: 0, word: None }, Tab { debtor: m[2], keeper: m[0], owed: 1.0, since: 0, word: None }];
        w.toll_takings.insert(id, 7.0);
        assert!(tribe(&w, &w.tribes[0]).contains("\"inns\":[1,2,3],\"tolls\":7.0,"));
    }

    #[test]
    fn a_market_tells_what_a_loan_costs_only_where_loans_have_a_price() {
        for interest_rates in [true, false] {
            let mut w = World::new(Config { interest_rates, ..Config::default() }, 3);
            let (tribe, id) = (w.tribes[0].id, w.tribes[0].members[0]);
            w.sim_mut(id).knows |= tech::with(&[Tech::Coinage]);
            w.sim_mut(id).age = crate::sim::ages::ADULT + 1;
            w.markets.push(trade::Market { cell: 7, tribe, people: 9, deals: 0, food: 0.0 });
            w.credit.rates.insert(7, 0.31);
            let shown = view(&w, 0, 0);
            assert!(!shown.contains("\"interest\"") != interest_rates && shown.contains("\"interest\":[[7,31]]") == interest_rates);
        }
    }

    #[test]
    fn a_view_tells_of_era_and_polity_nouns() {
        use crate::tribute::Bond;
        let mut w = World::new(Config { founding_tribes: 2, ..Config::default() }, 3);
        // Stone Age band by default.
        let shown = tribe(&w, &w.tribes[0]);
        assert!(shown.contains("\"era_id\":0,\"polity\":[\"band\",\"bands\"],"), "{shown}");
        // Neolithic tribe.
        w.tribes[0].era = Era::Neolithic;
        let shown = tribe(&w, &w.tribes[0]);
        assert!(shown.contains("\"era_id\":1,\"polity\":[\"tribe\",\"tribes\"],"), "{shown}");
        // Copper Age: people when non-chiefly, chiefdom when chiefly.
        w.tribes[0].era = Era::Copper;
        w.tribes[0].chiefdom = false;
        assert!(tribe(&w, &w.tribes[0]).contains("\"era_id\":2,\"polity\":[\"people\",\"peoples\"],"));
        w.tribes[0].chiefdom = true;
        assert!(tribe(&w, &w.tribes[0]).contains("\"era_id\":2,\"polity\":[\"chiefdom\",\"chiefdoms\"],"));
        // Bronze Age: realm without regime, kingdom / temple-state with statecraft regime.
        w.tribes[0].era = Era::Bronze;
        assert!(tribe(&w, &w.tribes[0]).contains("\"era_id\":3,\"polity\":[\"realm\",\"realms\"],"));
        w.tribes[0].state.regime = statecraft::Regime::Temple;
        assert!(tribe(&w, &w.tribes[0]).contains("\"era_id\":3,\"polity\":[\"temple-state\",\"temple-states\"],"));
        w.tribes[0].state.regime = statecraft::Regime::Kingship;
        assert!(tribe(&w, &w.tribes[0]).contains("\"era_id\":3,\"polity\":[\"kingdom\",\"kingdoms\"],"));
        // Iron Age: state without regime, empire when holding a tributary and paying none.
        w.tribes[0].era = Era::Iron;
        w.tribes[0].state.regime = statecraft::Regime::Chiefs;
        assert!(tribe(&w, &w.tribes[0]).contains("\"era_id\":4,\"polity\":[\"state\",\"states\"],"));
        let overlord = w.tribes[0].id;
        let other = w.tribes[1].id;
        w.tribes[1].pays_to = Some(Bond { to: overlord, since: 0, paid: 0.0 });
        assert!(tribe(&w, &w.tribes[0]).contains("\"era_id\":4,\"polity\":[\"empire\",\"empires\"],"));
        // A tributary that also holds a tributary of its own is not an empire.
        w.tribes[0].pays_to = Some(Bond { to: other, since: 0, paid: 0.0 });
        assert!(tribe(&w, &w.tribes[0]).contains("\"era_id\":4,\"polity\":[\"state\",\"states\"],"));
        w.tribes[0].pays_to = None;
        // With tech_eras off, era_id is null and polity falls back to tribe.
        w.cfg.tech_eras = false;
        assert!(tribe(&w, &w.tribes[0]).contains("\"era_id\":null,\"polity\":[\"tribe\",\"tribes\"],"));
    }

    #[test]
    fn a_view_tells_of_feasts_only_when_pantheons_are_on() {
        for pantheons in [true, false] {
            let mut w = World::new(Config { pantheons, ..Config::default() }, 3);
            let god = w.tribes[0].faith;
            let leader = w.tribes[0].members[0];
            if pantheons {
                w.activate(0);
                let _ = crate::calendar::due(&mut w, leader);
            }
            let shown = if pantheons { tribe(&w, &w.tribe) } else { tribe(&w, &w.tribes[0]) };
            assert_eq!(shown.contains("\"feasts\":["), pantheons, "{shown}");
            if pantheons {
                assert!(shown.contains(&format!("[{god},\"")), "{shown}");
            }
        }
    }
}
