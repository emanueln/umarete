//! Word of how a long run is getting on, a line at a time on stderr, so that
//! the report on stdout stays as it was.

use std::io::Write;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use umarete::eras::Era;
use umarete::world::World;

/// A run that is slow to get anywhere still says so this often.
const HEARTBEAT: Duration = Duration::from_secs(10);

pub struct Progress {
    on: bool,
    years: u32,
    runs: usize,
    started: Instant,
    state: Mutex<State>,
}

struct State {
    /// Years got through, over all runs, and runs that are over.
    done: u64,
    over: usize,
    /// When the last line was written, and how many years were done by then.
    said: Instant,
    said_done: u64,
}

impl Progress {
    pub fn new(on: bool, years: u32, runs: usize) -> Self {
        let started = Instant::now();
        Progress { on, years, runs, started, state: Mutex::new(State { done: 0, over: 0, said: started, said_done: 0 }) }
    }

    /// A year of one of the runs has ended. A lone run speaks every century.
    pub fn year(&self, world: &World) {
        if !self.on {
            return;
        }
        let mut state = self.state.lock().expect("no run panics while talking");
        state.done += 1;
        let century = self.runs == 1 && (world.month / 12).is_multiple_of(100);
        if century || state.said.elapsed() >= HEARTBEAT {
            self.say(&mut state, world);
        }
    }

    /// One of several runs is over; they speak together at every tenth of the way.
    pub fn over(&self, world: &World, stopped: bool) {
        if !self.on || self.runs == 1 {
            return;
        }
        let mut state = self.state.lock().expect("no run panics while talking");
        let total = self.total();
        let tenth = state.said_done * 10 / total;
        state.over += 1;
        // Those who died out have no more years to get through.
        if !stopped {
            state.done += u64::from(self.years.saturating_sub(world.month / 12));
        }
        if self.years >= 100 && state.done * 10 / total > tenth {
            self.say(&mut state, world);
        }
    }

    fn total(&self) -> u64 {
        (u64::from(self.years) * self.runs as u64).max(1)
    }

    fn say(&self, state: &mut State, world: &World) {
        // The pace since the last line, as the years get slower the more are alive.
        let rate = (state.done - state.said_done) as f64 / state.said.elapsed().as_secs_f64().max(1e-3);
        let left = self.total().saturating_sub(state.done);
        let mut line = if self.runs > 1 {
            format!("{} of {} runs over, {} of {} years", state.over, self.runs, state.done, self.total())
        } else {
            let mut line = format!("year {}/{}", world.month / 12, self.years);
            if let Some(date) = umarete::starts::ended(world) {
                line += &format!(" ({date})");
            }
            if let Some(y) = world.stats.yearly.last() {
                line += &format!(", {} alive, {} tribe{}", y.population, y.tribes, if y.tribes == 1 { "" } else { "s" });
                if world.cfg.tech_eras {
                    line += &format!(", {}", Era::ALL[y.latest_era as usize].name());
                }
            }
            line
        };
        line += &format!(", {} elapsed", clock(self.started.elapsed().as_secs_f64()));
        if rate > 0.0 && left > 0 {
            line += &format!(", about {} left ({:.0} years/min)", clock(left as f64 / rate), rate * 60.0);
        }
        // Nobody listening is no reason to lose the run.
        let _ = writeln!(std::io::stderr(), "{line}");
        (state.said, state.said_done) = (Instant::now(), state.done);
    }
}

fn clock(seconds: f64) -> String {
    let s = seconds.round() as u64;
    match s {
        0..60 => format!("{s}s"),
        60..3600 => format!("{}m{:02}s", s / 60, s % 60),
        _ => format!("{}h{:02}m", s / 3600, s / 60 % 60),
    }
}
