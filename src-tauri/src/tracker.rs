//! What capturing tracks: the decoder's interpreter turning messages into facts ([mmk_core::facts]), and
//! the fights made of those facts ([mmk_meter::Fights]).

use mmk_core::dps::World;
use mmk_core::facts::Interpreter;
use mmk_core::msg::Msg;
use mmk_core::pipeline::FlowKey;
use mmk_core::proto::v1::{self, event::Kind};
use mmk_meter::Fights;
use std::collections::HashMap;
use std::ops::{Deref, DerefMut};

/// What handling a message changed.
#[derive(Clone, Copy, Debug, Default)]
pub struct Change {
    /// Numbers of the fight going on.
    pub updated: bool,
    /// A fight closed.
    pub closed: bool,
    /// Where we are or who is who (worth saving for the next run).
    pub world: bool,
}

impl Change {
    fn add(&mut self, e: &v1::Event, c: mmk_meter::Change) {
        self.updated |= c.updated;
        self.closed |= c.closed;
        self.world |= matches!(e.kind, Some(Kind::Zone(_) | Kind::Actor(_) | Kind::IdChanged(_) | Kind::SelfNamed(_)));
    }
}

pub struct Tracker {
    interp: Interpreter,
    pub fights: Fights,
    evs: Vec<v1::Event>,
}

impl Deref for Tracker {
    type Target = Fights;
    fn deref(&self) -> &Fights {
        &self.fights
    }
}

impl DerefMut for Tracker {
    fn deref_mut(&mut self) -> &mut Fights {
        &mut self.fights
    }
}

impl Tracker {
    pub fn new(idle: f64) -> Self {
        Self { interp: Interpreter::new(), fights: Fights::new(idle), evs: vec![] }
    }

    /// Who was who and where, from an earlier run: taken over if its connection is still the one in use.
    pub fn resume(&mut self, w: World) {
        self.interp.resume(w);
    }

    pub fn world(&self) -> World {
        self.interp.world()
    }

    /// Names of the damage-over-time effects (their damage is told as the effect's).
    pub fn set_dots(&mut self, names: &HashMap<u32, String>) {
        self.interp.set_dots(names);
    }

    /// Connection `f` was already open when capture began.
    pub fn joined(&mut self, ts: f64, f: FlowKey) -> Change {
        let mut evs = std::mem::take(&mut self.evs);
        self.interp.joined(ts, f, &mut evs);
        let c = self.feed(&mut evs);
        self.evs = evs;
        c
    }

    pub fn handle(&mut self, ts: f64, flow: Option<FlowKey>, m: &Msg) -> Change {
        let mut evs = std::mem::take(&mut self.evs);
        self.interp.handle(ts, flow, m, &mut evs);
        let c = self.feed(&mut evs);
        self.evs = evs;
        c
    }

    fn feed(&mut self, evs: &mut Vec<v1::Event>) -> Change {
        let mut c = Change::default();
        for e in evs.drain(..) {
            let x = self.fights.event(&e);
            c.add(&e, x);
        }
        c
    }
}
