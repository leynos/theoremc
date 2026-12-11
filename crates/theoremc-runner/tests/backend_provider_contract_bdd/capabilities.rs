//! Capability exercise for the fake-provider scenario.
//!
//! Lifecycle and execution are exercised in separate helpers so each stays a
//! short, named step; the step that owns the scenario only assembles the rows.

use super::*;

/// Exercise every capability and store the rows the scenario asserts.
pub(super) fn exercise(state: &mut World) -> Result<(), String> {
    let environment = environment(&state.environment);
    let sources = ReleaseSourcePolicy::https_only();
    let planning = planning(&environment, &sources);
    let probe = ProbeContext::new(&planning, &state.runner);
    let backend = state
        .backend
        .as_ref()
        .ok_or_else(|| String::from("no fake backend is registered"))?;
    let home = state.home();
    let inputs = LifecycleInputs {
        backend,
        planning: &planning,
        probe: &probe,
        runner: &state.runner,
        home: &home,
    };
    let (installation, mut rows) = lifecycle_rows(&inputs)?;
    rows.extend(execution_rows(backend, &planning, &installation)?);
    state.installation = Some(installation);
    state.rows = rows;
    Ok(())
}

/// The inputs a lifecycle exercise shares.
struct LifecycleInputs<'a> {
    /// The fake backend.
    backend: &'a FakeBackend,
    /// The planning context.
    planning: &'a PlanningContext<'a>,
    /// The probe context.
    probe: &'a ProbeContext<'a>,
    /// The scripted runner.
    runner: &'a ScriptedCommandRunner,
    /// The installation root the scenario injected.
    home: &'a str,
}

/// Discover the installation and record the probe's program.
fn discover(
    inputs: &LifecycleInputs<'_>,
    runner: &ScriptedCommandRunner,
) -> Result<(Installation, String), String> {
    runner.expect(version_output());
    let installation = inputs
        .backend
        .lifecycle()
        .discover(inputs.probe, &DiscoveryRequest::default())
        .map_err(|error| error.to_string())?;
    let program = recorded_program(runner, 0)?;
    Ok((installation, program))
}

/// Resolve the release and plan its installation.
fn resolve_and_install(
    inputs: &LifecycleInputs<'_>,
) -> Result<(ResolvedRelease, InstallPlan), String> {
    let release = inputs
        .backend
        .lifecycle()
        .resolve(&VersionRequest::new(
            BackendVersion::new("1.2.3"),
            ChecksumPins::new(),
        ))
        .map_err(|error| error.to_string())?;
    let install = inputs
        .backend
        .lifecycle()
        .plan_install(&InstallRequest::new(
            &release,
            inputs.planning,
            Utf8Path::new("/work/staging"),
        ))
        .map_err(|error| error.to_string())?;
    Ok((release, install))
}

/// Check health and plan the preparation it implies.
fn check_and_prepare(
    inputs: &LifecycleInputs<'_>,
    installation: &Installation,
) -> Result<(HealthReport, String, InstallPlan), String> {
    inputs.runner.expect(check_output());
    let health = inputs
        .backend
        .lifecycle()
        .check(inputs.probe, installation)
        .map_err(|error| error.to_string())?;
    let program = recorded_program(inputs.runner, 1)?;
    let preparation = inputs
        .backend
        .lifecycle()
        .plan_preparation(&PreparationRequest::new(
            installation,
            &health,
            inputs.planning,
            PreparationPolicy::AllowToolchainInstall,
        ))
        .map_err(|error| error.to_string())?;
    Ok((health, program, preparation))
}

/// Exercise discovery, resolution, installation, health, and preparation.
fn lifecycle_rows(
    inputs: &LifecycleInputs<'_>,
) -> Result<(Installation, Vec<Vec<String>>), String> {
    let runner = inputs.runner;
    let home = inputs.home;
    let (installation, first_program) = discover(inputs, runner)?;
    let (release, install) = resolve_and_install(inputs)?;
    let (health, second_program, preparation) = check_and_prepare(inputs, &installation)?;
    let rows = vec![
        vec![
            String::from("discover"),
            format!("installation at {home}"),
            first_program,
        ],
        vec![
            String::from("resolve"),
            format!("release {}", release.version.as_str()),
            String::new(),
        ],
        vec![
            String::from("plan_install"),
            install_outcome(&install),
            String::new(),
        ],
        vec![
            String::from("check"),
            health_outcome(health.status),
            second_program,
        ],
        vec![
            String::from("plan_preparation"),
            preparation_outcome(&preparation),
            String::new(),
        ],
    ];
    Ok((installation, rows))
}

/// Exercise run planning and parsing, then replay planning and parsing.
fn execution_rows(
    backend: &FakeBackend,
    planning: &PlanningContext<'_>,
    installation: &Installation,
) -> Result<Vec<Vec<String>>, String> {
    let run_request = BackendRunRequest::new(RunTarget::ProofFile(Utf8PathBuf::from("proof.rs")));
    let execution = backend
        .execution()
        .ok_or_else(|| String::from("no execution capability"))?;
    let run_plan = execution
        .plan_run(planning, installation, &run_request)
        .map_err(|error| error.to_string())?;
    let run_result = execution
        .parse_run(&run_request, &output(b"target=proof.rs status=proved\n"))
        .map_err(|error| error.to_string())?;

    let replay_request = ReplayRequest::new(run_request, "playback.rs");
    let replay = backend
        .replay()
        .ok_or_else(|| String::from("no replay capability"))?;
    let replay_plan = replay
        .plan_replay(planning, installation, &replay_request)
        .map_err(|error| error.to_string())?;
    let replay_result = replay
        .parse_replay(&replay_request, &output(b""))
        .map_err(|error| error.to_string())?;

    Ok(vec![
        vec![
            String::from("plan_run"),
            run_outcome(&run_plan),
            String::new(),
        ],
        vec![
            String::from("parse_run"),
            parse_outcome(&run_result),
            String::new(),
        ],
        vec![
            String::from("plan_replay"),
            replay_plan_outcome(&replay_plan),
            String::new(),
        ],
        vec![
            String::from("parse_replay"),
            replay_parse_outcome(&replay_result),
            String::new(),
        ],
    ])
}

/// Describe an install plan's steps.
fn install_outcome(install: &InstallPlan) -> String {
    if install.steps().len() >= 3 {
        String::from("download, extract, normalize")
    } else {
        String::from("unexpected install plan")
    }
}

/// Describe a health report's status.
fn health_outcome(status: HealthStatus) -> String {
    match status {
        HealthStatus::MissingToolchain => String::from("healthy, toolchain missing"),
        _ => String::from("unexpected health status"),
    }
}

/// Describe a preparation plan's steps.
fn preparation_outcome(preparation: &InstallPlan) -> String {
    if preparation.steps().is_empty() {
        String::from("no toolchain step")
    } else {
        String::from("toolchain step")
    }
}

/// Return one of two labels depending on whether the plan's first argument
/// matches.
fn argument_label(plan: &RunPlan, expected: &str, matched: &str, unmatched: &str) -> String {
    let is_match = plan
        .command
        .argv
        .first()
        .is_some_and(|argument| argument.to_string_lossy() == expected);
    if is_match {
        String::from(matched)
    } else {
        String::from(unmatched)
    }
}

/// Describe a run plan's first argument.
fn run_outcome(plan: &RunPlan) -> String {
    argument_label(
        plan,
        "prove",
        "proof-file command",
        "unexpected run command",
    )
}

/// Describe a run result's first outcome.
fn parse_outcome(result: &BackendRunResult) -> String {
    if result
        .outcomes
        .first()
        .is_some_and(|outcome| outcome.status == ProofStatus::Proved)
    {
        String::from("one target proved")
    } else {
        String::from("unexpected proof outcome")
    }
}

/// Describe a replay plan's first argument.
fn replay_plan_outcome(plan: &RunPlan) -> String {
    argument_label(
        plan,
        "replay",
        "playback command",
        "unexpected replay command",
    )
}

/// Describe a replay result's artefacts.
fn replay_parse_outcome(result: &ReplayResult) -> String {
    if result.artefacts.len() == 1 {
        String::from("playback artefact")
    } else {
        String::from("unexpected replay result")
    }
}
