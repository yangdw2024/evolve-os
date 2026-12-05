//! Two-stage isolated execution nodes:
//! - [`ContainerSandboxNode`] (recommended for untrusted LLM mutations): runs build and
//!   verifier inside ephemeral Docker/Podman containers with `--network=none`,
//!   `--read-only`, non-root `--user`, `--cap-drop=ALL`, `--memory`, `--cpus`,
//!   `--pids-limit`, and hard timeout container kill.
//! - [`LocalSandboxNode`]: lightweight process-level sandbox for trusted local dev/CI.

pub mod container;
pub mod patch;
mod process;
pub mod sandbox;

pub use container::{ContainerRuntime, ContainerSandboxConfig, ContainerSandboxNode};
pub use patch::{apply_patch, files_sha256, parse_patch, validate_rel_path, PatchBlock};
pub use sandbox::{LocalSandboxConfig, LocalSandboxNode, SnapshotExecutionNode};
