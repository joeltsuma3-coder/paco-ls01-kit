#![no_std]
#![forbid(unsafe_code)]

pub const MESH_RND_LEN: usize = 109;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum MediaTier {
    Mode0Hold = 0,
    ReceiptBurst = 1,
    TextBeacon = 2,
    VoiceFec = 3,
    VideoLive = 4,
}

#[derive(Clone, Copy, Debug)]
pub struct LinkBudgetInput {
    pub margin_cdb: i32,
    pub temp_mc: i32,
    pub reserve_permille: u32,
}

pub fn shed_media_tier(current: MediaTier, inp: LinkBudgetInput) -> MediaTier {
    if inp.reserve_permille < 50 || inp.temp_mc >= 75_000 {
        return MediaTier::Mode0Hold;
    }
    let target = if inp.margin_cdb < 0 {
        MediaTier::ReceiptBurst
    } else if inp.margin_cdb < 600 || inp.temp_mc >= 60_000 {
        MediaTier::TextBeacon
    } else if inp.margin_cdb < 1200 || inp.reserve_permille < 200 {
        MediaTier::VoiceFec
    } else {
        MediaTier::VideoLive
    };
    if (target as u8) < (current as u8) {
        target
    } else {
        current
    }
}

pub const fn estimate_runtime_hours(usable_mwh: u64, avg_mw: u64) -> u64 {
    if avg_mw == 0 {
        return 0;
    }
    usable_mwh / avg_mw
}

pub const fn hex_qr_chars(frame_bytes: usize) -> usize {
    frame_bytes * 2
}

#[cfg(feature = "airgap-admission")]
pub mod airgap;

#[cfg(feature = "pqc-flight-v2")]
pub mod pqc_frame_v2;
