//! Ten exchanges as in a duel. Give both fighters the same head start on
//! health so they can see the blows add up before the last reckoning.
use super::*;

const ME: usize = 0;
const THEM: usize = 1;
const SIDES: [&str; 2] = ["me", "them"];

#[derive(Debug, Clone)]
struct Fighter {
    health: f32,
    most: f32,
    breath: f32,
    lungs: f32,
    skill: f32,
    strength: f32,
    nerve: f64,
}

impl Fighter {
    fn new(s: &Sim, backing: f32) -> Self {
        let constitution = s.combat_stat(Trait::Constitution);
        let most = 360.0 + (constitution / 5.0).floor();
        let lungs = 6.0 + constitution / 10.0;
        Self {
            health: most, most, breath: lungs, lungs,
            skill: (s.combat_stat(Trait::Dexterity) / 20.0).floor() + rest::TRAIN_DUEL_BONUS * s.skills[skills::FIGHTING] + backing,
            strength: s.combat_stat(Trait::Strength),
            nerve: (s.t(Trait::Ambition) as f64 / 100.0).clamp(0.0, 1.0),
        }
    }

    fn choose(&self, rng: &mut impl Rng) -> Deed {
        if self.health < self.most * 0.18 && rng.gen_bool(0.3 * (1.0 - self.nerve)) { Yield }
        else if self.breath < 2.0 || rng.gen_bool(if self.health < self.most * 0.4 { 0.23 } else { 0.09 }) { Guard }
        else if self.breath >= 3.0 && rng.gen_bool(0.1 + 0.32 * self.nerve) { Heavy }
        else { Strike }
    }

    fn roll(&mut self, d: Deed, open: bool, rng: &mut impl Rng) -> f32 {
        let tired = (self.lungs - self.breath) * (1.6 - self.lungs / 10.0).max(0.0);
        self.breath = (self.breath + match d { Guard => 3.0, Heavy => -3.0, _ => -1.0 }).clamp(0.0, self.lungs);
        rng.gen_range(1..=20) as f32 + self.skill - tired - if open { 3.0 } else { 0.0 } - if d == Heavy { 2.0 } else { 0.0 }
    }

    fn show(&self) -> String {
        format!("[{:.1},{:.1},{:.1},{:.1}]", self.health, self.most, self.breath, self.lungs)
    }
}

#[derive(Debug, Clone)]
pub(super) struct Bout {
    pub foe: SimId,
    fighters: [Fighter; 2],
    round: u8,
    open: Option<usize>,
    last: Vec<(Deed, &'static str)>,
    says: &'static str,
    pub done: Option<&'static str>,
}

pub(super) fn is_move(d: Deed) -> bool {
    matches!(d, Strike | Heavy | Guard | Yield | Spare | Kill)
}

impl Bout {
    pub fn new(w: &World, id: SimId, foe: SimId) -> Self {
        Self {
            foe, fighters: [Fighter::new(w.sim(id), 0.0), Fighter::new(w.sim(foe), crate::guards::stands(w, foe, id))],
            round: 0, open: None, last: vec![], done: None,
            says: "You face one another, and either of you may die.",
        }
    }

    fn moves(&self) -> &'static [Deed] {
        if self.done.is_some() { &[] }
        else if self.fighters[THEM].health <= 0.0 { &[Spare, Kill] }
        else { &[Strike, Heavy, Guard, Yield] }
    }

    pub fn offer(&self, d: Deed) -> Result<Offer, String> {
        require(self.moves().contains(&d), "finish the fight first")?;
        let says = match d {
            Strike => "An even blow.",
            Heavy => "Hit harder at the cost of breath and leave yourself open.",
            Guard => "Catch your breath and turn a heavy blow to your advantage.",
            Yield => "Take a beating and live.",
            Spare => "Let them live.",
            Kill => "Take their life.",
            _ => unreachable!(),
        };
        Ok(Offer { says: says.into(), ..Offer::default() })
    }

    fn exchange(&mut self, d: Deed, rng: &mut impl Rng) {
        self.round += 1;
        let other = self.fighters[THEM].choose(rng);
        self.last = vec![(d, "miss"), (other, "miss")];
        if d == Yield || other == Yield {
            let loser = usize::from(d != Yield);
            self.last[loser].1 = "yielded";
            self.fighters[loser].health = 0.0;
            self.open = None;
            self.says = if loser == ME { "You gave in." } else { "They gave in." };
            return;
        }
        let a = self.fighters[ME].roll(d, self.open == Some(ME), rng);
        let b = self.fighters[THEM].roll(other, self.open == Some(THEM), rng);
        let winner = usize::from(b > a);
        let loser = 1 - winner;
        let blows = [d, other];
        self.open = match (d, other) {
            (Heavy, Heavy) => None,
            (Heavy, _) => Some(ME),
            (_, Heavy) => Some(THEM),
            _ => None,
        };
        if d == Guard || other == Guard {
            self.last[ME].1 = "blocked";
            self.last[THEM].1 = "blocked";
            if blows[winner] != Guard {
                self.fighters[loser].health -= self.fighters[winner].strength * 0.25;
            }
            self.says = match (d, other) {
                (Guard, Heavy) => "You turned their heavy blow and left them off balance.",
                (Heavy, Guard) => "They turned your heavy blow and left you off balance.",
                (Guard, Guard) => "You both drew breath.",
                (Guard, _) => "You warded off their blow.",
                _ => "They warded off your blow.",
            };
        } else {
            self.fighters[loser].health -= self.fighters[winner].strength * if blows[winner] == Heavy { 1.65 } else { 1.0 };
            self.last[winner].1 = "hit";
            self.says = if winner == ME { "Your blow landed." } else { "Their blow landed." };
        }
        if self.round == 10 || self.fighters[loser].health <= 0.0 {
            let down = usize::from(self.fighters[ME].health > self.fighters[THEM].health);
            self.fighters[down].health = 0.0;
            self.last[down].1 = "down";
            self.open = None;
            self.says = if down == ME { "You went down." } else { "They went down at your feet." };
        }
    }

    pub fn show(&self, w: &World, names: &Names) -> String {
        let last = list(self.last.iter().enumerate(), |(i, (d, result))| format!(r#"["{}","{d}","{result}"]"#, SIDES[i]));
        format!(r#"{{"foe":{},"name":{},"round":{},"me":{},"them":{},"open":{},"last":{last},"says":{},"done":{},"deeds":{}}}"#,
            self.foe, called(names, w, self.foe), self.round, self.fighters[ME].show(), self.fighters[THEM].show(),
            or_null(self.open.map(|i| text(SIDES[i]))), text(self.says), or_null(self.done.map(text)), offers(w, self.moves().iter().copied()))
    }
}

pub(super) fn fight(w: &mut World, id: SimId, x: SimId, outcome: Option<violence::Outcome>) {
    if w.between_months() {
        violence::quarrel(w, id, x, outcome);
        feel(w, x, -0.5);
        return;
    }
    let grown = adults(w);
    let grudge = violence::Grudge { against: x, weight: violence::BEATEN, cause: violence::Cause::Beaten, feud: None };
    violence::resolve(w, id, x, grudge, (&grown, &grown), true, outcome);
    feel(w, x, -0.5);
}

pub(super) fn play(w: &mut World, id: SimId, d: Deed) -> String {
    let mut b = w.living.as_mut().unwrap().bout.take().unwrap();
    if !matches!(d, Spare | Kill) { b.exchange(d, &mut w.living_rng); }
    let held = b.fighters[ME].health <= 0.0;
    if held || matches!(d, Spare | Kill) {
        let killed = if held { (d == Yield).then_some(false) } else { Some(d == Kill) };
        fight(w, id, b.foe, Some(violence::Outcome { held, killed }));
        b.done = Some(if held { "lost" } else { "won" });
        b.says = match d {
            Yield => "You gave in and took a beating.",
            Spare => "You spared them.",
            Kill => "You killed them.",
            _ if w.sim(id).alive => "They beat you and let you live.",
            _ => "They killed you.",
        };
    }
    let said = b.says.into();
    if w.sim(id).alive { w.living.as_mut().unwrap().bout = Some(b); }
    said
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn odds_over_many_bouts() {
        let (mut w, m) = super::super::tests::world();
        w.activate(0);
        let mut rng = ChaCha8Rng::seed_from_u64(71);
        let mut expected = 0.0;
        let mut wins = [0; 3];
        let pairs = m.len().min(32);
        for i in 0..pairs {
            let (a, b) = (m[i], m[(i + 1) % pairs]);
            expected += duel(&w, w.sim(a), w.sim(b));
            let start = Bout::new(&w, a, b);
            for (style, won) in wins.iter_mut().enumerate() {
                for _ in 0..500 {
                    let mut fight = start.clone();
                    while fight.fighters.iter().all(|f| f.health > 0.0) {
                        let me = &fight.fighters[ME];
                        let d = if style == 0 { Strike }
                            else if style == 1 { me.choose(&mut rng) }
                            else if fight.open == Some(THEM) && me.breath >= 3.0 { Heavy }
                            else if me.breath <= 2.0 && fight.round < 8 { Guard }
                            else { Strike };
                        fight.exchange(d, &mut rng);
                    }
                    *won += usize::from(fight.fighters[ME].health > 0.0);
                }
            }
        }
        let odds = expected / pairs as f64;
        let rates = wins.map(|n| n as f64 / (pairs * 500) as f64);
        println!("{pairs} pairs, Fight {odds}, strike, like the foe, watch for openings {rates:?}");
        assert!((rates[1] - odds).abs() < 0.05);
        assert!(rates[2] > rates[1] && rates[2] < odds + 0.12);
    }
}
