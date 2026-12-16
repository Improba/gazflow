#[path = "support/ranked_case.rs"]
mod ranked_case;

use gazflow_study::nova::ranked::{
    AttemptOrigin, RankedCandidate, Ranker, RankingRequest, RANKING_SCHEMA, StationaryObjective,
    search_fixed_choices,
};

struct FakeRanker(&'static str, &'static str);

impl Ranker for FakeRanker {
    fn propose(&mut self, request: &RankingRequest<'_>) -> Result<Option<RankedCandidate>, String> {
        Ok(Some(RankedCandidate {
            schema_version: RANKING_SCHEMA.into(),
            problem_sha256: if self.1 == "current" {
                request.problem.problem_sha256.as_str().into()
            } else {
                self.1.into()
            },
            choices: [("machine".into(), self.0.into())].into(),
        }))
    }
}

#[test]
fn the_exhaustive_reference_replays_the_five_cases() {
    for (case, expected, count) in [
        ("nominal", Some(12.0), 2),
        ("indisponibilite", Some(15.0), 1),
        ("contre-exemple", None, 2),
        ("aucune-machine", None, 0),
        ("repli-apres-rejet", Some(15.0), 2),
    ] {
        assert!(ranked_case::CASES.contains(&case));
        let (study, nomination, plan) = ranked_case::load(case, false);
        let report = search_fixed_choices(&nomination, &study, &plan, None).unwrap();
        assert_eq!(report.best.as_ref().map(|row| row.objective_value), expected, "{case}");
        assert_eq!(report.attempts.len(), count, "{case}");
        assert!(!report.configurations_remaining, "{case}");
        if let Some(best) = report.best {
            let outlet = &best.point.boundaries()["c"];
            assert!((outlet.delivered_injection_kg_s + 40.0).abs() <= 1e-8);
            assert!((outlet.pressure_pa_abs - 4_076_138.065).abs() < 0.01);
        }
    }
}

#[test]
fn an_untrusted_ranking_reply_cannot_select_an_unavailable_machine_or_stale_case() {
    let (study, nomination, plan) = ranked_case::load("indisponibilite", false);
    for mut ranker in [FakeRanker("economique", "current"), FakeRanker("secours", "stale")] {
        let report = search_fixed_choices(&nomination, &study, &plan, Some(&mut ranker)).unwrap();
        assert!(report.ranking_diagnostic.is_some());
        assert_eq!(report.attempts.len(), 1);
        assert_eq!(report.attempts[0].origin, AttemptOrigin::Enumeration);
        assert_eq!(report.best.unwrap().objective_value, 15.0);
    }
}

#[test]
fn a_physically_rejected_candidate_is_recorded_and_never_awarded_its_ranking_weight() {
    let (study, nomination, plan) = ranked_case::load("repli-apres-rejet", false);
    let mut ranker = FakeRanker("economique", "current");
    let report = search_fixed_choices(&nomination, &study, &plan, Some(&mut ranker)).unwrap();
    assert_eq!(report.attempts.len(), 2);
    assert_eq!(report.attempts[0].origin, AttemptOrigin::Ranking);
    assert_eq!(report.attempts[0].choices["machine"], "economique");
    assert_eq!(report.attempts[0].status, "not_found");
    assert_eq!(report.attempts[0].objective_value, None);
    assert_eq!(report.attempts[1].origin, AttemptOrigin::Enumeration);
    assert_eq!(report.best.unwrap().objective_value, 15.0);
}

#[test]
fn a_short_budget_stays_inconclusive_and_input_power_is_measured_on_replay() {
    let (study, nomination, mut plan) = ranked_case::load("nominal", true);
    plan.objective = StationaryObjective::InputPower;
    plan.max_replays = 1;
    let report = search_fixed_choices(&nomination, &study, &plan, None).unwrap();
    assert!(report.configurations_remaining);
    let best = report.best.unwrap();
    let station = &best.point.replay().values().compressor_stations["station"];
    let electric: f64 = station.drives.iter().map(|drive| drive.electrical_input_w).sum();
    assert!(electric > 2e6 && electric < 5e6);
    assert_eq!(best.objective_value, electric);
    assert_eq!(best.choices["path"], "open");
}

#[cfg(feature = "nlp-ipopt")]
#[test]
fn the_optional_local_optimizer_replays_each_ranked_configuration_independently() {
    use gazflow_study::nova::{NovaEngine, SearchInput};

    let (study, nomination, plan) = ranked_case::load("nominal", false);
    let options: SearchInput = serde_json::from_value(serde_json::json!({
        "seed": 421, "max_starts": 2, "max_configurations": 2, "mass_tolerance_kg_s": 1e-8
    })).unwrap();
    let engine = NovaEngine::default();
    let prepared = engine.prepare(&study, &options).unwrap();
    let mut ranker = FakeRanker("economique", "current");
    let report = prepared.ranked_report(&nomination, &plan, Some(&mut ranker)).unwrap();
    assert_eq!(report.attempts.len(), 2);
    assert_eq!(report.attempts[0].origin, AttemptOrigin::Ranking);
    let best = report.best.unwrap();
    assert_eq!(best.objective_value, 12.0);
    assert!((best.point.boundaries()["c"].delivered_injection_kg_s + 40.0).abs() <= 1e-8);
}

#[test]
fn ranking_json_cannot_override_a_group_or_supply_solver_pressures() {
    for invalid in [
        r#"{"schema_version":"gazflow-discrete-ranking/v1","problem_sha256":"x","choices":{"machine":"one","machine":"two"}}"#,
        r#"{"schema_version":"gazflow-discrete-ranking/v1","problem_sha256":"x","choices":{"machine":"one"},"pressure_pa_abs":{"c":5000000}}"#,
    ] {
        assert!(serde_json::from_str::<RankedCandidate>(invalid).is_err());
    }
}
