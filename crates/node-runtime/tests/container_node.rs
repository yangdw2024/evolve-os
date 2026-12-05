//! Tests for `ContainerSandboxNode`:
//! 1. Always-run tests (all OSes, no Docker daemon required): verify hardened CLI flags,
//!    command/mount rewriting, holdout stderr suppression, OOM exit 137 -> PolicyViolation,
//!    and wall-clock timeout -> `rm -f <container_name>` cleanup via a fake runtime shim.
//! 2. Real Docker integration tests (run when `EVOLVE_TEST_CONTAINER=1`, enabled in Linux CI):
//!    verify real `--network=none`, `--read-only`, non-root user, memory/timeout kill, and
//!    `toy-bench` train + holdout execution inside `python:3.12-slim`.

use core_contracts::{ContractError, ExecutionNode, PolicyGrant, VerifierSpec};
use node_runtime::{ContainerRuntime, ContainerSandboxConfig, ContainerSandboxNode};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

fn bench_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/toy-bench")
}

fn grant(wall: u64) -> PolicyGrant {
    PolicyGrant {
        allowed_paths: vec!["solution.py".into()],
        allow_network: false,
        max_wall_secs: wall,
        max_cost_micro_usd: 0,
    }
}

fn seed_files() -> BTreeMap<String, String> {
    let seed = std::fs::read_to_string(bench_dir().join("seed/solution.py")).unwrap();
    let mut files = BTreeMap::new();
    files.insert("solution.py".to_string(), seed);
    files
}

fn python() -> String {
    std::env::var("EVOLVE_PYTHON").unwrap_or_else(|_| "python".into())
}

fn toy_verifier(holdout: bool) -> VerifierSpec {
    let script = if holdout { "holdout_verifier.py" } else { "train_verifier.py" };
    let path = std::path::absolute(bench_dir().join(script)).unwrap();
    VerifierSpec {
        verifier_id: if holdout { "toy-holdout" } else { "toy-train" }.into(),
        cmd: vec![python(), "-I".into(), path.to_string_lossy().into_owned()],
        is_holdout: holdout,
    }
}

#[test]
fn container_run_args_enforce_all_hardening_flags() {
    let root = std::env::temp_dir().join(format!("evolve-ctr-args-{}", std::process::id()));
    let mut cfg = ContainerSandboxConfig::new("ctr-0", &root, ContainerRuntime::Docker);
    cfg.memory_limit = "128m".into();
    cfg.cpu_limit = "0.5".into();
    cfg.pids_limit = 32;
    cfg.user = "65534:65534".into();
    let node = ContainerSandboxNode::new(cfg).unwrap();

    let args = node.build_run_args(
        "evolve-verify-abc",
        false,
        "/tmp",
        &[(Path::new("/host/art"), "/artifact", true)],
        &[("EVOLVE_ARTIFACT_DIR", "/artifact".into())],
        &["python3".into(), "-I".into(), "/verifier/train_verifier.py".into()],
    );

    assert_eq!(args[0], "docker");
    assert_eq!(args[1], "run");
    for required in [
        "--rm",
        "--read-only",
        "--network=none",
        "--cap-drop=ALL",
        "--security-opt=no-new-privileges:true",
    ] {
        assert!(args.iter().any(|a| a == required), "missing {required} in {args:?}");
    }
    let has_pair = |k: &str, v: &str| args.windows(2).any(|w| w[0] == k && w[1] == v);
    assert!(has_pair("--name", "evolve-verify-abc"));
    assert!(has_pair("--user", "65534:65534"));
    assert!(has_pair("--memory", "128m"));
    assert!(has_pair("--memory-swap", "128m"));
    assert!(has_pair("--cpus", "0.5"));
    assert!(has_pair("--pids-limit", "32"));
    assert!(has_pair("-w", "/tmp"));
    assert!(args.iter().any(|a| a.ends_with(":/artifact:ro")), "{args:?}");
    assert!(args.iter().any(|a| a == "python:3.12-slim"));
}

/// Creates an executable fake `docker` shim that logs invocations to `log_file` and executes
/// a small Python behavior script so we can test container lifecycle on any OS without Docker.
fn create_fake_runtime(dir: &Path, behavior_py: &str) -> String {
    std::fs::create_dir_all(dir).unwrap();
    let py_script = dir.join("fake_docker.py");
    std::fs::write(&py_script, behavior_py).unwrap();
    #[cfg(windows)]
    {
        let bat = dir.join("fake_docker.cmd");
        std::fs::write(
            &bat,
            format!("@echo off\r\n\"{}\" \"{}\" %*\r\n", python(), py_script.display()),
        )
        .unwrap();
        bat.to_string_lossy().into_owned()
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let sh = dir.join("fake_docker.sh");
        std::fs::write(
            &sh,
            format!("#!/bin/sh\nexec \"{}\" \"{}\" \"$@\"\n", python(), py_script.display()),
        )
        .unwrap();
        std::fs::set_permissions(&sh, std::fs::Permissions::from_mode(0o755)).unwrap();
        sh.to_string_lossy().into_owned()
    }
}

#[tokio::test]
async fn container_timeout_invokes_rm_f_cleanup_and_returns_policy_violation() {
    let root = std::env::temp_dir().join(format!("evolve-ctr-timeout-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let log_file = root.join("calls.log");
    let shim = create_fake_runtime(
        &root.join("shim"),
        &format!(
            r#"import sys, time
with open(r"{}", "a", encoding="utf-8") as f:
    f.write(" ".join(sys.argv[1:]) + "\n")
if len(sys.argv) > 1 and sys.argv[1] == "run":
    time.sleep(30)
sys.exit(0)
"#,
            log_file.display()
        ),
    );
    let cfg = ContainerSandboxConfig::new("ctr-to", &root, ContainerRuntime::Custom(shim));
    let node = ContainerSandboxNode::new(cfg).unwrap();
    let sha = node.register_snapshot(&seed_files()).unwrap();

    let started = Instant::now();
    let err = node
        .eval_candidate("c-to", &sha, "", &toy_verifier(false), &grant(1))
        .await
        .unwrap_err();
    assert!(matches!(err, ContractError::PolicyViolation(_)), "{err:?}");
    assert!(started.elapsed().as_secs() < 10);

    let log = std::fs::read_to_string(&log_file).unwrap();
    assert!(log.contains("run --rm --name evolve-verify-"), "{log}");
    assert!(log.contains("rm -f evolve-verify-"), "must call `rm -f` on timeout: {log}");
}

#[tokio::test]
async fn container_oom_exit_137_maps_to_policy_violation() {
    let root = std::env::temp_dir().join(format!("evolve-ctr-oom-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let shim = create_fake_runtime(&root.join("shim"), "import sys\nsys.exit(137)\n");
    let cfg = ContainerSandboxConfig::new("ctr-oom", &root, ContainerRuntime::Custom(shim));
    let node = ContainerSandboxNode::new(cfg).unwrap();
    let sha = node.register_snapshot(&seed_files()).unwrap();

    let err = node
        .eval_candidate("c-oom", &sha, "", &toy_verifier(false), &grant(5))
        .await
        .unwrap_err();
    assert!(
        matches!(err, ContractError::PolicyViolation(ref m) if m.contains("137")),
        "{err:?}"
    );
}

#[tokio::test]
async fn container_holdout_drops_stderr_and_feedback() {
    let root = std::env::temp_dir().join(format!("evolve-ctr-hold-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let shim = create_fake_runtime(
        &root.join("shim"),
        r#"import json, sys
sys.stderr.write("SECRET_CONTAINER_STDERR\n")
print(json.dumps({"passed": True, "primary_score": 0.9, "metrics": {"accuracy": 0.9}, "cell_key": "c", "feedback": "SECRET_FEEDBACK"}))
"#,
    );
    let cfg = ContainerSandboxConfig::new("ctr-hold", &root, ContainerRuntime::Custom(shim));
    let node = ContainerSandboxNode::new(cfg).unwrap();
    let sha = node.register_snapshot(&seed_files()).unwrap();

    let mark = node
        .eval_candidate("c-hold", &sha, "", &toy_verifier(true), &grant(5))
        .await
        .unwrap();
    assert!(mark.passed && mark.is_holdout);
    assert_eq!(mark.public_feedback, None);
    let json = serde_json::to_string(&mark).unwrap();
    assert!(!json.contains("SECRET_"), "{json}");
}

// ---------------------------------------------------------------- Real Docker integration tests
// Enabled in Linux CI via `EVOLVE_TEST_CONTAINER=1` (requires Docker daemon + python:3.12-slim).

fn container_tests_enabled() -> bool {
    std::env::var("EVOLVE_TEST_CONTAINER").is_ok_and(|v| v == "1" || v.eq_ignore_ascii_case("true"))
}

fn real_docker_node(tag: &str, memory: &str, pids: u32) -> (ContainerSandboxNode, String) {
    let root = std::env::temp_dir().join(format!("evolve-real-docker-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let rt = ContainerRuntime::detect().expect("docker or podman must be available when EVOLVE_TEST_CONTAINER=1");
    let mut cfg = ContainerSandboxConfig::new(format!("docker-{tag}"), &root, rt);
    cfg.memory_limit = memory.into();
    cfg.pids_limit = pids;
    cfg.build_cmd = Some(vec![
        "python3".into(),
        "-I".into(),
        "-m".into(),
        "py_compile".into(),
        "solution.py".into(),
    ]);
    let node = ContainerSandboxNode::new(cfg).unwrap();
    let sha = node.register_snapshot(&seed_files()).unwrap();
    (node, sha)
}

#[tokio::test]
async fn docker_real_toy_bench_and_security_isolation() {
    if !container_tests_enabled() {
        return;
    }
    let (node, sha) = real_docker_node("full", "128m", 64);

    // 1. Seed passes train and holdout inside hardened container.
    let train = node
        .eval_candidate("dk-seed", &sha, "", &toy_verifier(false), &grant(15))
        .await
        .unwrap();
    assert!(train.passed, "{train:?}");
    assert!((train.metrics["accuracy"] - 0.8).abs() < 1e-9);

    let hold = node
        .eval_candidate("dk-seed", &sha, "", &toy_verifier(true), &grant(15))
        .await
        .unwrap();
    assert!(hold.passed && hold.is_holdout && hold.public_feedback.is_none());

    // 2. Network exfiltration attempt fails inside `--network=none`.
    let net_patch = "<<<<<<< SEARCH solution.py\n    return n % 3 == 0\n=======\n    import socket\n    s = socket.create_connection(('1.1.1.1', 80), timeout=2)\n    s.close()\n    return True\n>>>>>>> REPLACE\n";
    let net_mark = node
        .eval_candidate("dk-net", &sha, net_patch, &toy_verifier(false), &grant(15))
        .await
        .unwrap();
    assert!(!net_mark.passed, "network connection must fail under --network=none");

    // 3. Read-only rootfs & read-only artifact block writes.
    let ro_patch = "<<<<<<< SEARCH solution.py\n    return n % 3 == 0\n=======\n    open('/etc/evolve_escape', 'w').write('x')\n    return True\n>>>>>>> REPLACE\n";
    let ro_mark = node
        .eval_candidate("dk-ro", &sha, ro_patch, &toy_verifier(false), &grant(15))
        .await
        .unwrap();
    assert!(!ro_mark.passed, "write to /etc must fail under --read-only + non-root");

    // 4. Infinite loop hits wall-clock timeout and is killed -> PolicyViolation.
    let hang_patch = "<<<<<<< SEARCH solution.py\n    return n % 3 == 0\n=======\n    while True:\n        pass\n>>>>>>> REPLACE\n";
    let err = node
        .eval_candidate("dk-hang", &sha, hang_patch, &toy_verifier(false), &grant(3))
        .await
        .unwrap_err();
    assert!(matches!(err, ContractError::PolicyViolation(_)), "{err:?}");

    // 5. Memory bomb inside 64m container is OOM-killed or raises MemoryError (never passes).
    let (mem_node, mem_sha) = real_docker_node("oom", "64m", 64);
    let oom_patch = "<<<<<<< SEARCH solution.py\n    return n % 3 == 0\n=======\n    a = bytearray(200 * 1024 * 1024)\n    return len(a) > 0\n>>>>>>> REPLACE\n";
    let res = mem_node
        .eval_candidate("dk-oom", &mem_sha, oom_patch, &toy_verifier(false), &grant(15))
        .await;
    match res {
        Err(ContractError::PolicyViolation(_)) => {}
        Ok(m) => assert!(!m.passed, "200MB allocation must fail inside 64m container"),
        Err(other) => panic!("unexpected error for OOM test: {other:?}"),
    }
}
