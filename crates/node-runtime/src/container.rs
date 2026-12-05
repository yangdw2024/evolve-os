//! Kernel-isolated container execution backend (`docker` or `podman`).
//!
//! Enforces true OS-level isolation for untrusted LLM mutations:
//! - `--network=none` (kernel network namespace, unless `grant.allow_network == true`)
//! - `--read-only` root filesystem + bounded `--tmpfs /tmp:rw,nosuid,size=64m`
//! - non-root user (`--user 65534:65534` by default)
//! - `--cap-drop=ALL` and `--security-opt=no-new-privileges:true`
//! - strict cgroup caps: `--memory`, `--memory-swap`, `--cpus`, `--pids-limit`
//! - hard wall-clock timeout followed by `<runtime> rm -f <container_name>`
//! - two-stage separation: build runs on `/work`; verifier runs in a fresh container with
//!   `/artifact:ro` and `/verifier:ro` mounted read-only; holdout stderr is never captured.

use crate::patch::{apply_patch, files_sha256};
use crate::process::run_limited;
use crate::sandbox::{
    copy_tree_readonly, enforce_boundaries, failure_mark, io_transient, load_snapshot_from,
    mark_from_output, path_allowed, register_snapshot_in, write_files, SandboxDir,
    SnapshotExecutionNode,
};
use async_trait::async_trait;
use core_contracts::{ContractError, ExecutionNode, Mark, PolicyGrant, VerifierSpec};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContainerRuntime {
    Docker,
    Podman,
    /// Custom executable path (primarily for tests or non-standard installs).
    Custom(String),
}

impl ContainerRuntime {
    pub fn binary(&self) -> &str {
        match self {
            ContainerRuntime::Docker => "docker",
            ContainerRuntime::Podman => "podman",
            ContainerRuntime::Custom(bin) => bin.as_str(),
        }
    }

    /// Probes `docker` then `podman` via `--version`.
    pub fn detect() -> Result<Self, ContractError> {
        for rt in [ContainerRuntime::Docker, ContainerRuntime::Podman] {
            if std::process::Command::new(rt.binary())
                .arg("--version")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|s| s.success())
            {
                return Ok(rt);
            }
        }
        Err(ContractError::Internal(
            "no container runtime found on PATH (install Docker or Podman, or pass --sandbox local for trusted dev runs)".into(),
        ))
    }
}

#[derive(Debug, Clone)]
pub struct ContainerSandboxConfig {
    pub node_id: String,
    pub runtime: ContainerRuntime,
    /// OCI image with Python 3 installed (default: `python:3.12-slim`).
    pub image: String,
    /// Immutable content-addressed snapshots (`<root>/snapshots`).
    pub snapshot_root: PathBuf,
    /// Per-evaluation host staging root (`<root>/work`).
    pub work_root: PathBuf,
    /// Optional Stage-1 build command executed inside the build container at `/work`.
    pub build_cmd: Option<Vec<String>>,
    /// Container-side Python executable name used when rewriting host Python verifier commands.
    pub container_python: String,
    /// Non-root `uid:gid` (default: `65534:65534`, i.e. `nobody:nogroup`).
    pub user: String,
    /// Cgroup memory limit (e.g. `"256m"`). Applied to both `--memory` and `--memory-swap`.
    pub memory_limit: String,
    /// Cgroup CPU quota (e.g. `"1.0"`).
    pub cpu_limit: String,
    /// Cgroup PID cap preventing fork bombs (default: `64`).
    pub pids_limit: u32,
    /// Tmpfs mount spec for `/tmp` inside the read-only container.
    pub tmpfs_spec: String,
    pub keep_workdirs: bool,
    pub max_feedback_bytes: usize,
    pub max_artifact_bytes: u64,
}

impl ContainerSandboxConfig {
    pub fn new(
        node_id: impl Into<String>,
        root: impl Into<PathBuf>,
        runtime: ContainerRuntime,
    ) -> Self {
        let root = root.into();
        Self {
            node_id: node_id.into(),
            runtime,
            image: "python:3.12-slim".into(),
            snapshot_root: root.join("snapshots"),
            work_root: root.join("work"),
            build_cmd: None,
            container_python: "python3".into(),
            user: "65534:65534".into(),
            memory_limit: "256m".into(),
            cpu_limit: "1.0".into(),
            pids_limit: 64,
            tmpfs_spec: "/tmp:rw,nosuid,size=64m".into(),
            keep_workdirs: false,
            max_feedback_bytes: 2_000,
            max_artifact_bytes: 16 * 1024 * 1024,
        }
    }
}

pub struct ContainerSandboxNode {
    cfg: ContainerSandboxConfig,
}

/// Host-side minimal env so the `docker`/`podman` CLI can talk to its daemon.
fn runtime_cli_env() -> Vec<(String, String)> {
    let mut env = Vec::new();
    for key in [
        "PATH",
        "SYSTEMROOT",
        "PATHEXT",
        "COMSPEC",
        "WINDIR",
        "HOME",
        "USERPROFILE",
        "XDG_RUNTIME_DIR",
        "DOCKER_HOST",
        "DOCKER_CONFIG",
        "CONTAINER_HOST",
        "TEMP",
        "TMP",
    ] {
        if let Ok(v) = std::env::var(key) {
            env.push((key.to_string(), v));
        }
    }
    env
}

fn is_python_exe(cmd0: &str) -> bool {
    let name = Path::new(cmd0)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(cmd0)
        .to_ascii_lowercase();
    name == "python"
        || name == "python3"
        || name == "python.exe"
        || name == "python3.exe"
        || name.starts_with("python3.")
}

/// Rewrites a host verifier command for container execution.
/// If any argument points to an existing host file, its parent directory is mounted read-only
/// at `/verifier` and the argument is rewritten to `/verifier/<filename>`.
pub(crate) fn rewrite_verifier_cmd(
    cmd: &[String],
    container_python: &str,
) -> (Option<PathBuf>, Vec<String>) {
    let mut mount_dir: Option<PathBuf> = None;
    let mut out = Vec::with_capacity(cmd.len());
    for (idx, arg) in cmd.iter().enumerate() {
        if idx == 0 && is_python_exe(arg) {
            out.push(container_python.to_string());
            continue;
        }
        let p = Path::new(arg);
        if idx > 0 && p.is_file() {
            if let (Some(parent), Some(file_name)) = (p.parent(), p.file_name()) {
                let abs_parent = std::path::absolute(parent).unwrap_or_else(|_| parent.to_path_buf());
                if mount_dir.is_none() {
                    mount_dir = Some(abs_parent.clone());
                }
                if mount_dir.as_ref() == Some(&abs_parent) {
                    out.push(format!("/verifier/{}", file_name.to_string_lossy()));
                    continue;
                }
            }
        }
        out.push(arg.clone());
    }
    (mount_dir, out)
}

/// Ensures host staging directories are world-readable so the non-root container user (`65534`)
/// can traverse `/artifact` and `/work` on Linux.
#[cfg(unix)]
fn chmod_world_readable(dir: &Path, writable: bool) {
    use std::os::unix::fs::PermissionsExt;
    let dir_mode = if writable { 0o777 } else { 0o555 };
    let file_mode = if writable { 0o666 } else { 0o444 };
    let _ = fs::set_permissions(dir, fs::Permissions::from_mode(dir_mode));
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                chmod_world_readable(&p, writable);
            } else {
                let _ = fs::set_permissions(&p, fs::Permissions::from_mode(file_mode));
            }
        }
    }
}

#[cfg(not(unix))]
fn chmod_world_readable(_dir: &Path, _writable: bool) {}

impl ContainerSandboxNode {
    pub fn new(mut cfg: ContainerSandboxConfig) -> Result<Self, ContractError> {
        let abs = |p: &Path| std::path::absolute(p).map_err(|e| io_transient("resolve sandbox root", e));
        cfg.snapshot_root = abs(&cfg.snapshot_root)?;
        cfg.work_root = abs(&cfg.work_root)?;
        fs::create_dir_all(&cfg.snapshot_root).map_err(|e| io_transient("create snapshot root", e))?;
        fs::create_dir_all(&cfg.work_root).map_err(|e| io_transient("create work root", e))?;
        Ok(Self { cfg })
    }

    pub fn config(&self) -> &ContainerSandboxConfig {
        &self.cfg
    }

    pub fn register_snapshot(&self, files: &BTreeMap<String, String>) -> Result<String, ContractError> {
        register_snapshot_in(&self.cfg.snapshot_root, files)
    }

    pub fn load_snapshot(&self, sha: &str) -> Result<BTreeMap<String, String>, ContractError> {
        load_snapshot_from(&self.cfg.snapshot_root, sha)
    }

    /// Builds the full `<runtime> run ...` argument vector. Exposed for unit tests.
    pub fn build_run_args(
        &self,
        container_name: &str,
        allow_network: bool,
        workdir: &str,
        mounts: &[(&Path, &str, bool)],
        env_vars: &[(&str, String)],
        inner_cmd: &[String],
    ) -> Vec<String> {
        let mut args = vec![
            self.cfg.runtime.binary().to_string(),
            "run".into(),
            "--rm".into(),
            "--name".into(),
            container_name.to_string(),
            "--read-only".into(),
            "--cap-drop=ALL".into(),
            "--security-opt=no-new-privileges:true".into(),
            "--user".into(),
            self.cfg.user.clone(),
            "--memory".into(),
            self.cfg.memory_limit.clone(),
            "--memory-swap".into(),
            self.cfg.memory_limit.clone(),
            "--cpus".into(),
            self.cfg.cpu_limit.clone(),
            "--pids-limit".into(),
            self.cfg.pids_limit.to_string(),
            "--tmpfs".into(),
            self.cfg.tmpfs_spec.clone(),
            "-w".into(),
            workdir.to_string(),
        ];
        if !allow_network {
            args.push("--network=none".into());
        }
        for (host_path, container_path, read_only) in mounts {
            let mode = if *read_only { "ro" } else { "rw" };
            args.push("-v".into());
            args.push(format!("{}:{}:{mode}", host_path.to_string_lossy(), container_path));
        }
        for (k, v) in env_vars {
            args.push("-e".into());
            args.push(format!("{k}={v}"));
        }
        args.push(self.cfg.image.clone());
        args.extend(inner_cmd.iter().cloned());
        args
    }

    async fn force_remove_container(&self, container_name: &str) {
        let _ = Command::new(self.cfg.runtime.binary())
            .args(["rm", "-f", container_name])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .await;
    }

    #[allow(clippy::too_many_arguments)]
    async fn run_container(
        &self,
        container_name: &str,
        allow_network: bool,
        workdir: &str,
        mounts: &[(&Path, &str, bool)],
        env_vars: &[(&str, String)],
        inner_cmd: &[String],
        wall: Duration,
        capture_stderr: bool,
    ) -> Result<crate::process::ProcOutcome, ContractError> {
        let full_cmd = self.build_run_args(
            container_name,
            allow_network,
            workdir,
            mounts,
            env_vars,
            inner_cmd,
        );
        let cli_env = runtime_cli_env();
        let res = run_limited(&full_cmd, &self.cfg.work_root, &cli_env, wall, capture_stderr).await;
        if matches!(res, Err(ContractError::PolicyViolation(_))) {
            // Ensure the daemon-side container is terminated and removed, not left running.
            self.force_remove_container(container_name).await;
        }
        res
    }
}

impl SnapshotExecutionNode for ContainerSandboxNode {
    fn register_snapshot(&self, files: &BTreeMap<String, String>) -> Result<String, ContractError> {
        ContainerSandboxNode::register_snapshot(self, files)
    }
}

#[async_trait]
impl ExecutionNode for ContainerSandboxNode {
    fn node_id(&self) -> &str {
        &self.cfg.node_id
    }

    async fn eval_candidate(
        &self,
        candidate_id: &str,
        base_commit_sha: &str,
        patch_payload: &str,
        verifier: &VerifierSpec,
        grant: &PolicyGrant,
    ) -> Result<Mark, ContractError> {
        if grant.max_wall_secs == 0 {
            return Err(ContractError::PolicyViolation("max_wall_secs must be > 0".into()));
        }
        let wall = Duration::from_secs(grant.max_wall_secs);
        let base = self.load_snapshot(base_commit_sha)?;
        let (files, touched) = if patch_payload.trim().is_empty() {
            (base, Vec::new())
        } else {
            apply_patch(&base, patch_payload)?
        };
        if let Some(bad) = touched.iter().find(|p| !path_allowed(p, &grant.allowed_paths)) {
            return Err(ContractError::PolicyViolation(format!(
                "patch touches `{bad}` outside allowed_paths {:?}",
                grant.allowed_paths
            )));
        }
        let artifact_sha = files_sha256(&files);
        let sandbox = SandboxDir::create(&self.cfg.work_root, candidate_id, self.cfg.keep_workdirs)?;
        let tag = uuid::Uuid::new_v4().simple().to_string();

        // ---- Stage 1: untrusted materialize + optional build inside ephemeral container.
        let work = sandbox.sub("work")?;
        write_files(&work, &files)?;
        chmod_world_readable(&work, true);
        if let Some(build) = &self.cfg.build_cmd {
            let mut inner_build = build.clone();
            if let Some(first) = inner_build.first_mut() {
                if is_python_exe(first) {
                    *first = self.cfg.container_python.clone();
                }
            }
            let build_name = format!("evolve-build-{}", &tag[..12]);
            let env = vec![
                ("PYTHONDONTWRITEBYTECODE", "1".to_string()),
                ("PYTHONHASHSEED", "0".to_string()),
                ("HOME", "/tmp".to_string()),
                ("TMPDIR", "/tmp".to_string()),
            ];
            let out = self
                .run_container(
                    &build_name,
                    grant.allow_network,
                    "/work",
                    &[(&work, "/work", false)],
                    &env,
                    &inner_build,
                    wall,
                    true,
                )
                .await?;
            if !out.success {
                if out.code == Some(137) {
                    return Err(ContractError::PolicyViolation(
                        "build container killed with exit 137 (OOM or SIGKILL)".into(),
                    ));
                }
                let fb = format!("build failed (exit {:?}):\n{}", out.code, out.stderr);
                return Ok(failure_mark(
                    self.cfg.max_feedback_bytes,
                    candidate_id,
                    verifier,
                    &artifact_sha,
                    "build_failed",
                    fb,
                ));
            }
        }
        enforce_boundaries(&work, self.cfg.max_artifact_bytes)?;

        // ---- Stage 2: read-only artifact + isolated verifier container (never has network).
        let artifact = sandbox.path.join("artifact");
        copy_tree_readonly(&work, &artifact)?;
        chmod_world_readable(&artifact, false);

        let (verifier_dir, inner_cmd) = rewrite_verifier_cmd(&verifier.cmd, &self.cfg.container_python);
        let mut mounts: Vec<(&Path, &str, bool)> = vec![(&artifact, "/artifact", true)];
        if let Some(ref vdir) = verifier_dir {
            mounts.push((vdir.as_path(), "/verifier", true));
        }
        let env = vec![
            ("PYTHONDONTWRITEBYTECODE", "1".to_string()),
            ("PYTHONHASHSEED", "0".to_string()),
            ("HOME", "/tmp".to_string()),
            ("TMPDIR", "/tmp".to_string()),
            ("EVOLVE_ARTIFACT_DIR", "/artifact".to_string()),
            ("EVOLVE_WALL_SECS", grant.max_wall_secs.to_string()),
            ("EVOLVE_IS_HOLDOUT", if verifier.is_holdout { "1" } else { "0" }.to_string()),
        ];
        let verify_name = format!("evolve-verify-{}", &tag[..12]);
        let out = self
            .run_container(
                &verify_name,
                false,
                "/tmp",
                &mounts,
                &env,
                &inner_cmd,
                wall,
                !verifier.is_holdout,
            )
            .await?;
        mark_from_output(
            self.cfg.max_feedback_bytes,
            candidate_id,
            verifier,
            &artifact_sha,
            out,
        )
    }
}
