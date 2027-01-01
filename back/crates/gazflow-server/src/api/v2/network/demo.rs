//! Versioned local examples. The catalogue and calculation resolver use the same
//! profile selection rules. No client-supplied field can opt into this profile.
use super::{Fingerprint, NetworkDocument, Pressure, Problem, Result};

use serde::{Deserialize, Serialize};

const EXAMPLES: [(&str, &str); 2] = [
    (
        "nomination_jour",
        include_str!("../../../../demos/gaslib11/v1/nomination-jour.scn"),
    ),
    (
        "nomination_pointe",
        include_str!("../../../../demos/gaslib11/v1/nomination-pointe.scn"),
    ),
];

#[derive(Deserialize, Serialize)]
pub(super) struct Profile {
    version: String,
    network_sha256: Fingerprint,
    #[serde(skip_serializing)]
    installed_scn_sha256: Fingerprint,
    verification_pressure_node: String,
    verification_initial_pressure_pa_abs: Pressure,
    #[cfg(feature = "nlp-ipopt")]
    #[serde(skip_serializing)]
    stations: std::collections::BTreeMap<String, gazflow_core::network::StationControl>,
    #[serde(skip_deserializing)]
    pub(super) nomination_ids: Vec<String>,
}

impl Profile {
    pub(super) fn for_document(document: &NetworkDocument) -> Result<Option<Self>> {
        if !document.local_catalog || document.network_id != "GasLib-11" {
            return Ok(None);
        }
        let profile: Self =
            serde_json::from_str(include_str!("../../../../demos/gaslib11/v1/profile.json"))
                .map_err(Problem::internal)?;
        Ok((profile.network_sha256 == document.network_sha256).then_some(profile))
    }

    pub(super) fn examples(&self) -> impl Iterator<Item = (&'static str, &'static str)> + use<> {
        EXAMPLES.into_iter()
    }

    pub(super) fn matches_installed(&self, hash: &Fingerprint) -> bool {
        &self.installed_scn_sha256 == hash
    }

    #[cfg(feature = "nlp-ipopt")]
    pub(super) fn defaults(self) -> gazflow_study::nova::NominationDefaults {
        gazflow_study::nova::NominationDefaults {
            pressure_node: self.verification_pressure_node,
            initial_pressure: self.verification_initial_pressure_pa_abs,
            pressure_source: "gaslib11_nomination_profile",
            stations: self.stations,
            controls_source: "gaslib11_service_profile",
        }
    }
}

pub(super) fn recommended(document: &NetworkDocument, has_profile: bool) -> bool {
    has_profile || (document.local_catalog && document.network_id == "GasLib-135")
}
