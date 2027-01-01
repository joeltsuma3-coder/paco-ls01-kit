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

#[cfg(all(test, feature = "experimental-ssm"))]
mod bridge_tests {
    use super::*;
    use paco_core::reflex_ssm::{FixedQ16, TripKind};
    use paco_core::ActuatorReceipt;

    fn make_bridge() -> ActuatorReceiptBridge<1> {
        ActuatorReceiptBridge {
            last_epoch: 0,
            last_seq: 0,
            last_action: [FixedQ16::ZERO; 1],
            latched_veto: false,
            last_trip_kind: None,
        }
    }

    #[test]
    fn trip_latches_veto_and_disarms_pd() {
        let mut pd = ActuatorPd::new();
        pd.init();
        pd.armed = true;
        let mut bridge = make_bridge();

        let receipt = ActuatorReceipt {
            epoch: 1,
            seq: 1,
            action: [FixedQ16::ZERO; 1],
            tripped: true,
            trip_kind: Some(TripKind::StateEnvelope),
        };

        assert_eq!(bridge.ingest(&mut pd, &receipt), PdAction::VetoStop);
        assert!(bridge.latched_veto);
        assert!(!pd.armed);
        assert_eq!(bridge.last_trip_kind, Some(TripKind::StateEnvelope));
    }

    #[test]
    fn non_monotonic_receipt_latches_veto() {
        let mut pd = ActuatorPd::new();
        pd.init();
        pd.armed = true;
        let mut bridge = make_bridge();

        let ok_receipt = ActuatorReceipt {
            epoch: 1,
            seq: 2,
            action: [FixedQ16::ZERO; 1],
            tripped: false,
            trip_kind: None,
        };
        assert_eq!(bridge.ingest(&mut pd, &ok_receipt), PdAction::None);

        let replay = ActuatorReceipt {
            epoch: 1,
            seq: 2,
            action: [FixedQ16::ZERO; 1],
            tripped: false,
            trip_kind: None,
        };
        assert_eq!(bridge.ingest(&mut pd, &replay), PdAction::VetoStop);
        assert!(bridge.latched_veto);
        assert!(!pd.armed);
    }
}
