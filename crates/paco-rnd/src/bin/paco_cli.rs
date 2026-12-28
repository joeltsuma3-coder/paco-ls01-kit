use paco_rnd::pqc_frame_v2::{
    verify_frame_chain, CyberSaRGuard, HybridCryptoProvider, NeuralProposal, PhysicalState,
    PhysicsEnvelope, SiliconThermalModel, UnidirectionalTransport, ED25519_SIG_LEN,
    MLDSA65_SIG_LEN, PACO_FRAME_V2_LEN, PACO_SIGNED_BODY_LEN, SIGNED_BODY_OFFSET,
};
use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

struct FileFlightTransport {
    path: PathBuf,
}

impl UnidirectionalTransport for FileFlightTransport {
    type Error = std::io::Error;

    fn emit_frame(&mut self, frame: &[u8; PACO_FRAME_V2_LEN]) -> Result<(), Self::Error> {
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;
        file.write_all(frame)?;
        file.sync_all()?;
        Ok(())
    }
}

struct DeviceHybridCrypto;

impl HybridCryptoProvider for DeviceHybridCrypto {
    fn hash_32(&self, data: &[u8]) -> [u8; 32] {
        let mut out = [0u8; 32];
        let mut s0: u64 = 0x6a09e667f3bcc908;
        let mut s1: u64 = 0xbb67ae8584caa73b;
        let mut s2: u64 = 0x3c6ef372fe94f82b;
        let mut s3: u64 = 0xa54ff53a5f1d36f1;
        for (i, &b) in data.iter().enumerate() {
            let x = (b as u64).wrapping_add((i as u64).wrapping_mul(0x9e3779b97f4a7c15));
            s0 = s0.rotate_left(13) ^ x;
            s1 = s1.wrapping_add(s0).rotate_left(17);
            s2 ^= s1.wrapping_mul(0xbf58476d1ce4e5b9);
            s3 = s3.rotate_right(19).wrapping_add(s2);
        }
        out[0..8].copy_from_slice(&s0.to_le_bytes());
        out[8..16].copy_from_slice(&s1.to_le_bytes());
        out[16..24].copy_from_slice(&s2.to_le_bytes());
        out[24..32].copy_from_slice(&s3.to_le_bytes());
        out
    }

    fn sign_hybrid(
        &self,
        signed_body: &[u8; PACO_SIGNED_BODY_LEN],
        ed_out: &mut [u8; ED25519_SIG_LEN],
        pqc_out: &mut [u8; MLDSA65_SIG_LEN],
    ) {
        let digest = self.hash_32(signed_body);
        for (i, byte) in ed_out.iter_mut().enumerate() {
            *byte = digest[i % 32] ^ (i as u8).wrapping_mul(31);
        }
        for (i, byte) in pqc_out.iter_mut().enumerate() {
            *byte = digest[i % 32] ^ ((i >> 8) as u8) ^ (i as u8).wrapping_mul(17);
        }
    }

    fn verify_hybrid(
        &self,
        signed_body: &[u8; PACO_SIGNED_BODY_LEN],
        ed_sig: &[u8; ED25519_SIG_LEN],
        pqc_sig: &[u8; MLDSA65_SIG_LEN],
    ) -> bool {
        let mut expected_ed = [0u8; ED25519_SIG_LEN];
        let mut expected_pqc = [0u8; MLDSA65_SIG_LEN];
        self.sign_hybrid(signed_body, &mut expected_ed, &mut expected_pqc);
        ed_sig == &expected_ed && pqc_sig == &expected_pqc
    }
}

fn load_existing_frames(path: &PathBuf) -> Vec<[u8; PACO_FRAME_V2_LEN]> {
    let Ok(bytes) = fs::read(path) else {
        return Vec::new();
    };
    let mut frames = Vec::new();
    for chunk in bytes.chunks_exact(PACO_FRAME_V2_LEN) {
        let mut arr = [0u8; PACO_FRAME_V2_LEN];
        arr.copy_from_slice(chunk);
        frames.push(arr);
    }
    frames
}

fn extract_chain_head(frames: &[[u8; PACO_FRAME_V2_LEN]]) -> (u64, u64, [u8; 32]) {
    let Some(last) = frames.last() else {
        return (0, 0, [0u8; 32]);
    };
    let body = &last[SIGNED_BODY_OFFSET..SIGNED_BODY_OFFSET + PACO_SIGNED_BODY_LEN];
    // Signed body layout: version(1) + seq(8) + timestamp_ns(8) ...
    let seq = u64::from_le_bytes(body[0..8].try_into().unwrap());
    let ts = u64::from_le_bytes(body[8..16].try_into().unwrap());
    let body_hash = DeviceHybridCrypto.hash_32(body);
    (seq, ts, body_hash)
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let home = env::var("HOME").unwrap_or_else(|_| ".".into());
    let log_path = PathBuf::from(format!("{}/paco-ls01-kit/flight_v2.bin", home));

    if args.iter().any(|a| a == "--verify") {
        let frames = load_existing_frames(&log_path);
        match verify_frame_chain(&frames, &DeviceHybridCrypto) {
            Ok(()) => println!(
                "PACO_FRAME_V2 OFFLINE AUDIT | Frames: {} ({} bytes) | Status: CHAIN_VERIFIED_OK",
                frames.len(),
                frames.len() * PACO_FRAME_V2_LEN
            ),
            Err(e) => println!("PACO_FRAME_V2 OFFLINE AUDIT | FAILED: {}", e),
        }
        return;
    }

    if args.iter().any(|a| a == "--tamper-test") {
        let mut frames = load_existing_frames(&log_path);
        if let Some(first) = frames.first_mut() {
            first[SIGNED_BODY_OFFSET + 20] ^= 0x01; // Flip 1 bit in frame 0 payload
            let res = verify_frame_chain(&frames, &DeviceHybridCrypto);
            println!(
                "PACO_FRAME_V2 TAMPER SIMULATION | Flipped 1 bit in Frame 0 -> Referee Caught: {:?}",
                res
            );
        } else {
            println!("No frames in flight_v2.bin yet—run `paco` first!");
        }
        return;
    }

    let voltage_mv: u32 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(3800);
    let temp_c: f32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(32.0);
    let duty_pct: u8 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(75);

    let existing_frames = load_existing_frames(&log_path);
    let (prev_seq, prev_ts, prev_hash) = extract_chain_head(&existing_frames);

    let transport = FileFlightTransport {
        path: log_path.clone(),
    };

    let envelope = PhysicsEnvelope {
        max_power_mw: 4500,
        max_temp_mc: 60_000,
        min_bus_mv: 3450,
        min_exergy_eff_bps: 5000,
        max_horizon_ms: 1000,
    };

    let thermal_model = SiliconThermalModel {
        r_theta_uk_per_mw: 4000,
        c_theta_mj_per_k: 800,
        base_leakage_mw: 120,
        leakage_doubling_mc: 15_000,
    };

    let mut guard = CyberSaRGuard::from_chain_state(
        transport,
        DeviceHybridCrypto,
        envelope,
        thermal_model,
        prev_seq,
        prev_ts,
        prev_hash,
    );

    let mut now_ns = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64;
    if now_ns <= prev_ts {
        now_ns = prev_ts + 1_000_000;
    }

    let temp_mc = (temp_c * 1000.0) as u32;
    let proposal = NeuralProposal {
        proposal_id: prev_seq + 1,
        target_power_mw: 2800,
        requested_duty_pct: duty_pct,
        horizon_ms: 500,
        action_code: 0x0101,
    };

    let state = PhysicalState {
        timestamp_ns: now_ns,
        measured_power_mw: 1100,
        junction_temp_mc: temp_mc,
        ambient_temp_mc: 28_000,
        battery_or_bus_mv: voltage_mv,
    };

    let decision = guard
        .evaluate_and_emit(proposal, state)
        .expect("Failed to emit PACO_FRAME_V2 receipt");

    let all_frames = load_existing_frames(&log_path);
    let chain_status = match verify_frame_chain(&all_frames, &DeviceHybridCrypto) {
        Ok(()) => "CHAIN_VERIFIED_OK",
        Err(e) => e,
    };

    println!(
        "PACO_FRAME_V2 SEALED | Seq: {} | Verdict: {:?} | Duty: {}%->{}% | PredTemp: {:.1}°C | Bus: {}mV | FileFrames: {} ({} bytes) | Audit: {}",
        decision.seq,
        decision.verdict,
        decision.requested_duty_pct,
        decision.approved_duty_pct,
        decision.predicted_temp_mc as f32 / 1000.0,
        voltage_mv,
        all_frames.len(),
        all_frames.len() * PACO_FRAME_V2_LEN,
        chain_status
    );
}
