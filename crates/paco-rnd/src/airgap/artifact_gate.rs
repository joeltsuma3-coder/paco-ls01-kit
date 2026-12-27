#![forbid(unsafe_code)]

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArtifactKind {
    DistilledPolicy,
    QuantizedWeights,
    RegressionFixture,
    RuleManifest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdmissionDecision {
    Admit,
    RejectSizeExceedsCap,
    RejectZeroDigest,
    RejectEmptySource,
    RejectMissingSignatureProof,
}

#[derive(Clone, Copy, Debug)]
pub struct ArtifactManifest {
    pub kind: ArtifactKind,
    pub payload_bytes: u64,
    pub max_allowed_bytes: u64,
    pub content_sha256: [u8; 32],
    pub has_pinned_sig_proof: bool,
}

/// Fail-closed offline admission check for sneakernet / one-way-imported artifacts.
pub const fn admit_airgapped_artifact(manifest: &ArtifactManifest) -> AdmissionDecision {
    if manifest.payload_bytes == 0 {
        return AdmissionDecision::RejectEmptySource;
    }
    if manifest.payload_bytes > manifest.max_allowed_bytes {
        return AdmissionDecision::RejectSizeExceedsCap;
    }
    if !manifest.has_pinned_sig_proof {
        return AdmissionDecision::RejectMissingSignatureProof;
    }

    let mut i = 0;
    let mut all_zero = true;
    while i < 32 {
        if manifest.content_sha256[i] != 0 {
            all_zero = false;
            break;
        }
        i += 1;
    }
    if all_zero {
        return AdmissionDecision::RejectZeroDigest;
    }

    AdmissionDecision::Admit
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn admits_valid_signed_artifact() {
        let m = ArtifactManifest {
            kind: ArtifactKind::RegressionFixture,
            payload_bytes: 4096,
            max_allowed_bytes: 1_048_576,
            content_sha256: [0x5A; 32],
            has_pinned_sig_proof: true,
        };
        assert_eq!(admit_airgapped_artifact(&m), AdmissionDecision::Admit);
    }

    #[test]
    fn rejects_unsigned_or_oversized_artifact() {
        let unsigned = ArtifactManifest {
            kind: ArtifactKind::DistilledPolicy,
            payload_bytes: 512,
            max_allowed_bytes: 4096,
            content_sha256: [0x11; 32],
            has_pinned_sig_proof: false,
        };
        assert_eq!(
            admit_airgapped_artifact(&unsigned),
            AdmissionDecision::RejectMissingSignatureProof
        );

        let oversized = ArtifactManifest {
            kind: ArtifactKind::QuantizedWeights,
            payload_bytes: 8192,
            max_allowed_bytes: 4096,
            content_sha256: [0x22; 32],
            has_pinned_sig_proof: true,
        };
        assert_eq!(
            admit_airgapped_artifact(&oversized),
            AdmissionDecision::RejectSizeExceedsCap
        );
    }
}
