#![forbid(unsafe_code)]

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PdEvent {
    ChannelSignal(u32),
    TimerTick,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PdAction {
    None,
    NotifyChannel(u32),
    VetoStop,
}

pub trait ProtectionDomain {
    fn init(&mut self);
    fn notified(&mut self, channel: u32) -> PdAction;
}

pub struct PacoRndPd {
    pub initialized: bool,
    pub last_channel: Option<u32>,
}

impl PacoRndPd {
    pub const fn new() -> Self {
        Self { initialized: false, last_channel: None }
    }
}

impl core::default::Default for PacoRndPd {
    fn default() -> Self {
        Self::new()
    }
}

impl ProtectionDomain for PacoRndPd {
    fn init(&mut self) {
        self.initialized = true;
    }

    fn notified(&mut self, channel: u32) -> PdAction {
        self.last_channel = Some(channel);
        PdAction::None
    }
}

pub struct PacoCorePd {
    pub initialized: bool,
    pub veto_latched: bool,
}

impl PacoCorePd {
    pub const fn new() -> Self {
        Self { initialized: false, veto_latched: false }
    }
}

impl core::default::Default for PacoCorePd {
    fn default() -> Self {
        Self::new()
    }
}

impl ProtectionDomain for PacoCorePd {
    fn init(&mut self) {
        self.initialized = true;
        self.veto_latched = false;
    }

    fn notified(&mut self, channel: u32) -> PdAction {
        if self.veto_latched {
            return PdAction::VetoStop;
        }
        PdAction::NotifyChannel(channel)
    }
}

pub struct ActuatorPd {
    pub initialized: bool,
    pub armed: bool,
}

impl ActuatorPd {
    pub const fn new() -> Self {
        Self { initialized: false, armed: false }
    }
}

impl core::default::Default for ActuatorPd {
    fn default() -> Self {
        Self::new()
    }
}

impl ProtectionDomain for ActuatorPd {
    fn init(&mut self) {
        self.initialized = true;
        self.armed = false;
    }

    fn notified(&mut self, _channel: u32) -> PdAction {
        if !self.initialized || !self.armed {
            return PdAction::VetoStop;
        }
        PdAction::None
    }
}

#[cfg(feature = "experimental-ssm")]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ActuatorReceiptBridge<const A: usize> {
    pub last_epoch: u64,
    pub last_seq: u64,
    pub last_action: [paco_core::reflex_ssm::FixedQ16; A],
    pub latched_veto: bool,
    pub last_trip_kind: Option<paco_core::reflex_ssm::TripKind>,
}

#[cfg(feature = "experimental-ssm")]
impl<const A: usize> ActuatorReceiptBridge<A> {
    pub fn ingest(
        &mut self,
        pd: &mut ActuatorPd,
        receipt: &paco_core::ActuatorReceipt<A>,
    ) -> PdAction {
        if !pd.initialized {
            self.latched_veto = true;
            pd.armed = false;
            return PdAction::VetoStop;
        }

        if receipt.tripped {
            self.latched_veto = true;
            self.last_trip_kind = receipt.trip_kind;
            pd.armed = false;
            return PdAction::VetoStop;
        }

        let monotonic = receipt.epoch > self.last_epoch
            || (receipt.epoch == self.last_epoch && receipt.seq > self.last_seq);
        if !monotonic {
            self.latched_veto = true;
            pd.armed = false;
            return PdAction::VetoStop;
        }

        self.last_epoch = receipt.epoch;
        self.last_seq = receipt.seq;
        self.last_action = receipt.action;
        self.last_trip_kind = None;

        if !pd.armed {
            return PdAction::VetoStop;
        }
        PdAction::None
    }
}
