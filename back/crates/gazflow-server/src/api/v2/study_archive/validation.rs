//! Consistency of an archived study: scenario, engine, calendar and published instants.

use super::*;

pub(super) fn duration(request: &Map<String, Value>) -> std::result::Result<f64, &'static str> {
    request
        .get("duration_s")
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite() && *value > 0.0)
        .ok_or("durée strictement positive attendue")
}

pub(super) fn validate_scenario(scenario: &Scenario) -> std::result::Result<(), &'static str> {
    if scenario.units != units() {
        return Err("unités SI et pression absolue requises");
    }
    if !valid_origin(&scenario.start_utc) || scenario.source.trim().is_empty() {
        return Err("origine UTC ou source du scénario invalide");
    }
    let request = &scenario.request;
    for field in [
        "network_id",
        "delivery",
        "output_times_s",
        "output_mode",
        "preset",
        "calendar_origin",
    ] {
        if request.contains_key(field) {
            return Err("option de transport ou préréglage dans le scénario");
        }
    }
    if ![
        "model_options",
        "solver_options",
        "initial",
        "boundary_profiles",
    ]
    .iter()
    .all(|field| request.get(*field).is_some_and(Value::is_object))
        || !request
            .get("closure")
            .and_then(|closure| closure.get("max_cell_length_m"))
            .and_then(Value::as_f64)
            .is_some_and(|value| value.is_finite() && value > 0.0)
    {
        return Err("entrées explicites et maillage résolu requis");
    }
    duration(request)?;
    Ok(())
}

pub(in crate::api::v2) fn valid_origin(origin: &str) -> bool {
    if origin.len() != 20
        || !origin.is_ascii()
        || &origin[4..5] != "-"
        || &origin[7..8] != "-"
        || &origin[10..11] != "T"
        || &origin[13..14] != ":"
        || &origin[16..17] != ":"
        || !origin.ends_with('Z')
    {
        return false;
    }
    let number = |from, to| {
        let field: &str = &origin[from..to];
        field
            .bytes()
            .all(|byte| byte.is_ascii_digit())
            .then(|| field.parse::<u16>().ok())
            .flatten()
    };
    let (Some(year), Some(month), Some(day), Some(hour), Some(minute), Some(second)) = (
        number(0, 4),
        number(5, 7),
        number(8, 10),
        number(11, 13),
        number(14, 16),
        number(17, 19),
    ) else {
        return false;
    };
    let Ok(month) = Month::try_from(month as u8) else {
        return false;
    };
    year > 0
        && Date::from_calendar_date(i32::from(year), month, day as u8).is_ok()
        && Time::from_hms(hour as u8, minute as u8, second as u8).is_ok()
}

pub(super) fn validate_engine(engine: &Engine) -> Result<()> {
    let optional_hex = |value: &Option<String>, len| {
        value
            .as_deref()
            .is_none_or(|value| lowercase_hex(value, len))
    };
    let features: BTreeSet<_> = engine.features.iter().collect();
    if !optional_hex(&engine.revision, 40)
        || !lowercase_hex(&engine.cargo_lock_sha256, 64)
        || !optional_hex(&engine.binary_sha256, 64)
        || engine.profile.is_empty()
        || features.len() != engine.features.len()
        || engine.features.iter().any(String::is_empty)
    {
        return Err(Problem::input("engine.json", "provenance moteur invalide"));
    }
    Ok(())
}

pub(super) fn lowercase_hex(value: &str, len: usize) -> bool {
    value.len() == len
        && value
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

pub(super) fn validate_calendar(
    calendar: &Calendar,
    publication: &Publication,
    duration: f64,
) -> std::result::Result<(), &'static str> {
    for times in [&calendar.output_times_s, &calendar.accepted_times_s] {
        if times
            .iter()
            .any(|time| !(time.is_finite() && 0.0 < *time && *time <= duration))
            || times.windows(2).any(|pair| pair[0] >= pair[1])
        {
            return Err("instants strictement croissants dans l’horizon requis");
        }
    }
    let end = calendar.accepted_times_s.last().copied().unwrap_or(0.0);
    if calendar.status == SolverStatus::Converged && end != duration {
        return Err("horizon incomplet pour un calcul convergé");
    }
    if !valid_reason(calendar.status != SolverStatus::Converged, &calendar.reason) {
        return Err("motif du calcul incompatible avec son statut");
    }
    for &forced in calendar
        .output_times_s
        .iter()
        .take_while(|time| **time <= end)
    {
        if !includes_time(&calendar.accepted_times_s, forced) {
            return Err("fin de pas imposée absente du calendrier intégré");
        }
    }
    let failed = publication.status == PublicationStatus::Failed;
    let expected = expected_publication(calendar, duration, publication.output_mode);
    let valid_times = if failed {
        publication.times_s.len() < expected.len() && expected.starts_with(&publication.times_s)
    } else {
        publication.times_s == expected
    };
    if !valid_times || !valid_reason(failed, &publication.reason) {
        return Err("publication incompatible avec le calendrier intégré");
    }
    Ok(())
}

fn valid_reason(failed: bool, reason: &Option<String>) -> bool {
    match reason {
        Some(reason) => failed && !reason.trim().is_empty(),
        None => !failed,
    }
}

fn includes_time(times: &[f64], time: f64) -> bool {
    times
        .binary_search_by(|probe| probe.total_cmp(&time))
        .is_ok()
}

pub(super) fn expected_publication(calendar: &Calendar, duration: f64, mode: OutputMode) -> Vec<f64> {
    calendar
        .accepted_times_s
        .iter()
        .copied()
        .filter(|&time| {
            mode == OutputMode::AllSteps
                || time == duration
                || includes_time(&calendar.output_times_s, time)
        })
        .collect()
}
