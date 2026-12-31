"""Reuse evidence per compiled Rust unit target under Lay's exclusive worker lease."""
from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import shlex
import shutil
import stat
import subprocess
import tempfile

from .contracts import (KNOWN_SCHEMA, ContractError, canonical_json, file_sha256,
                        validate_manifest_shape)
from .discovery import build_directory
from .execution import HARNESS_PATH, sandbox_root

# These records describe prior runs. A compiler reference still takes precedence.
NOTES = {"CONTINUE.md", "DEVELOPMENT.md", "tech_debt/README.md",
         "docs/development/lay2-handoff.md", "docs/development/td121-core-experiments.md",
         "docs/history/lay2-handoff.md", "docs/history/td121-core-experiments.md",
         "tech_debt/closed.md", "tech_debt/history-2026-10-17.md",
         "tests/manual/window_checklist.md"}
# These standalone suites have independent gates in check-lay-{changed,full}.
# Do not extend this to helpers, data or a glob. As with notes, a direct
# compiler input is part of every consuming target's identity.
DESKTOP_SUITES = {
    "tests/test_firefox_compat_adapter.py", "tests/test_firefox_double_shift_probe.py",
    "tests/test_kde_ime_startup.py", "tests/test_ime_client_setup.py",
}
# The architecture gate runs independently. Its generated Rust input is
# covered by dep-info for direct consumers and the binary hash for linkers.
GRAPH_OUTPUTS = {"graphify-out/" + name for name in (
    ".graphify_labels.json", "graph.json", "manifest.json", "GRAPH_REPORT.md",
    "source_graph_binding.json",
)}


def digest(value) -> str:
    return hashlib.sha256(json.dumps(value, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def fingerprint(path: Path) -> str:
    # Rust test executables can be hundreds of MiB.
    value = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            value.update(chunk)
    return value.hexdigest()


REQUEST_ENV = "LAY_DEVELOPMENT_SOURCE_REQUEST"


def input_names(root: Path, roots: tuple[str, ...] = ()) -> set[str]:
    """Keep normal Git discovery plus every file delivered to this mirror."""
    listed = subprocess.check_output(
        ["git", "ls-files", "-co", "--exclude-standard", "-z", "--", *roots], cwd=root
    )
    names = set(listed.decode().split("\0")) - {""}
    marker = os.environ.get(REQUEST_ENV)
    if not marker:
        return names
    request = Path(marker)
    if root != request.parent.parent / "workspace":
        return names  # A separate fixture in a child process has its own inventory.
    # A tracked file can match .gitignore on the source machine. A mirror
    # without that Git history would silently omit it. Never write its index.
    snapshot = json.loads(request.read_bytes())
    if snapshot.get("workspace_dir") != str(root):
        raise ValueError("development source request belongs to another workspace")
    for row in snapshot["files"]:
        name = row["path"]
        path = Path(name)
        if (not path.parts or path.is_absolute() or path.as_posix() != name
                or ".." in path.parts or ".git" in path.parts or "\0" in name):
            raise ValueError("invalid development source name")
        if not roots or path.parts[0] in roots:
            names.add(name)
    return names


SOURCE_ROOTS = (
    ".cargo",
    "Cargo.lock",
    "Cargo.toml",
    "LICENSE",
    "benches",
    "build.rs",
    "data",
    "examples",
    "rust-toolchain.toml",
    "scripts",
    "src",
    "systemd",  # l3_online_resource_contract embeds the service via include_str!
    "tests",
    "vendor",
)


def source_content(root: Path) -> tuple[int, str]:
    paths = sorted(
        relative
        for relative in input_names(root, SOURCE_ROOTS)
        if (root / relative).is_file()
    )
    digest = hashlib.sha256()
    for relative in paths:
        path = root / relative
        digest.update(relative.encode("utf-8"))
        digest.update(b"\0")
        digest.update(str(path.stat().st_mode & 0o777).encode("ascii"))
        digest.update(b"\0")
        digest.update(bytes.fromhex(fingerprint(path)))
    return len(paths), digest.hexdigest()


def inputs(root: Path) -> dict[str, str]:
    result = {}
    for name in input_names(root):
        path = root / name
        if path.is_symlink():
            raise ValueError("unresolved symlink")
        if path.is_file():
            result[name] = f"{path.stat().st_mode}:{file_sha256(path)}"
    return result


def environment() -> str:
    # The harness itself sets a fixed environment in execution.clean_environment.
    # An unrecognised worker image cannot supply a reusable result.
    system = ["/etc/machine-id", "/proc/sys/kernel/random/boot_id", "/var/lib/dpkg/status",
              "/etc/ld.so.cache", "/etc/dbus-1/session.conf", "/etc/dbus-1/session-local.conf"]
    sysroot = subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip()
    binaries = [shutil.which(name) for name in ("bwrap", "rustc", "cargo")]
    binaries.extend([f"{sysroot}/bin/rustc", f"{sysroot}/bin/cargo", "/usr/bin/python3", "/bin/bash",
                     shutil.which("dbus-daemon", path=HARNESS_PATH)])
    if not all(binaries) or not Path("/var/lib/dpkg/status").is_file():
        raise ValueError("unidentified worker")
    files = {}
    for name in system + binaries:
        path = Path(name)
        if name in binaries and (not path.is_file() or not os.access(path, os.X_OK)):
            raise ValueError("unavailable test helper")
        files[name] = (str(path.resolve()), path.stat().st_mode, fingerprint(path)) if path.is_file() else None
    return digest([os.uname(), os.getuid(), files, os.environ.get("LAY_RESOURCE_PROFILE")])


def dependencies(root: Path, executable: Path) -> set[str]:
    """Require rustc's matching dep-info and executable rules, including #[path] imports."""
    dep = executable.with_suffix(".d")
    rules = [line for line in dep.read_text().splitlines() if line][:2]
    if len(rules) != 2 or not rules[0].startswith(f"{dep}: ") or not rules[1].startswith(f"{executable}: "):
        raise ValueError("unrecognised dep-info")
    sources = rules[0].removeprefix(f"{dep}: ")
    if not sources or sources != rules[1].removeprefix(f"{executable}: "):
        raise ValueError("inconsistent dep-info")
    paths = set()
    logical = sandbox_root(root)
    for path in shlex.split(sources):
        dependency = Path(path)
        if dependency.is_relative_to(logical):
            dependency = dependency.relative_to(logical)
        source = (root / dependency).resolve()
        build = executable.parent.parent / "build"
        if source.is_relative_to(build) and source.relative_to(build).match("lay-*/out/*.rs"):
            paths.add(str(source))
        else:
            paths.add(source.relative_to(root).as_posix())
    return paths


_REGISTRY = "scripts/test-lanes/manifest.json"
_KNOWN = "scripts/test-lanes/known_failures.json"


def registry_inputs(manifest: dict, known: dict, shared: dict) -> tuple[dict, dict]:
    """Scope only canonical, validated rows. Preserve mode and all other policy."""
    try:
        validate_manifest_shape(manifest)
    except ContractError as error:
        raise ValueError("unverified registry shape") from error

    def verified(path, value):
        mode, sep, observed = shared.get(path, "").partition(":")
        expected = hashlib.sha256(canonical_json(value).encode()).hexdigest()
        if not sep or observed != expected:
            raise ValueError("unmatched test registry")
        return mode, observed

    mode, bound = verified(_REGISTRY, manifest)
    known_mode, _ = verified(_KNOWN, known)
    if (known.get("schema") != KNOWN_SCHEMA or known.get("manifest_sha256") != bound
            or known.get("failure_count") != 0 or known.get("failures") != []):
        raise ValueError("unverified known-failure binding")

    # The counts are derived from the validated rows. Discovery and comparison
    # still run for all rows, and finish() checks the full input inventory.
    common = {k: v for k, v in manifest.items() if k not in {"tests", "counts", "isolation_counts"}}
    shared[_REGISTRY] = mode
    shared[_KNOWN] = (known_mode, {k: v for k, v in known.items() if k != "manifest_sha256"})
    rows = {}
    for row in manifest["tests"]:
        rows.setdefault(row["target"], []).append(row)
    return common, rows


def target_keys(root: Path, manifest: dict, artifacts: dict, files: dict, worker: str,
                *, target_dir: Path, known: dict, diagnostics: dict | None = None, inventories=None) -> dict:
    """Only unit tests can reuse. Integration tests scan files dynamically."""
    units = {row["target"] for row in manifest["tests"]
             if row["lane"] == "correctness" and row["target"].startswith(("bin:", "lib:"))}
    build = build_directory(root, target_dir)

    def build_path(path: Path) -> str:
        if sandbox_root(root) == root:
            return str(path)
        # Cargo's target directory moves with each snapshot. Its internal
        # layout, generated file contents, executable mode and bytes must match.
        return path.resolve(strict=True).relative_to(build).as_posix()

    deps = {}
    generated = {}
    for target in units:
        paths = dependencies(root, Path(artifacts[target]["executable"]))
        outputs = {p for p in paths if Path(p).is_absolute()}
        generated[target] = {build_path(Path(p)): fingerprint(Path(p)) for p in outputs}
        paths -= outputs
        if not paths or paths - files.keys():
            raise ValueError("untracked compiler input")
        deps[target] = paths

    # Private binary modules may also be read as text by their own tests.
    # Unknown files and library sources remain shared. Every actual compiler
    # consumer participates even when a file belongs to a different directory.
    owned = {path for paths in deps.values() for path in paths
             if path.startswith("src/bin/") and path.endswith(".rs")}
    private = owned | NOTES | DESKTOP_SUITES | GRAPH_OUTPUTS
    receipt = "src/generated/architecture_graph_receipt.json"
    if receipt in deps.get("lib:lay", set()):
        private.add(receipt)
    shared = {p: v for p, v in files.items() if p not in private}
    policy, rows = registry_inputs(manifest, known, shared)
    base = digest([worker, policy, shared])
    # These hashes explain a miss. Only the original complete key authorizes reuse.
    if diagnostics is not None:
        common = {"worker": worker, "shared": digest(shared)}
        if inventories is not None:
            inventories[common["shared"]] = shared
    keys = {}
    for name, paths in deps.items():
        exe = Path(artifacts[name]["executable"])
        if name.startswith("bin:"):
            owner = name.split(":")[1].replace("-", "_")
            paths.update(p for p in owned if p.startswith(f"src/bin/{owner}/"))
        executable = [build_path(exe), exe.stat().st_mode, fingerprint(exe)]
        sources = {path: files[path] for path in paths}
        owner_rows = rows.get(name, [])
        keys[name] = digest([base, name, owner_rows, *executable, generated[name], sources])
        if diagnostics is not None:
            diagnostics[name] = dict(common, manifest=digest([policy, owner_rows]),
                                     executable=digest(executable),
                                     generated=digest(generated[name]), sources=digest(sources))
            if inventories is not None:
                inventories[diagnostics[name]["sources"]] = sources
                inventories[diagnostics[name]["executable"]] = executable
                inventories[diagnostics[name]["generated"]] = generated[name]
    return keys


def input_diff(before, after):
    """Compare paths with mode:sha256 identities (or projected registry rows)."""
    def split(value):
        if isinstance(value, (tuple, list)):  # JSON round trip of known-failure policy
            return value[0], list(value[1:])
        return value.partition(":")[::2]

    changes = {}
    for path in sorted(before.keys() | after.keys()):
        if path not in before:
            changes[path] = "added"
        elif path not in after:
            changes[path] = "removed"
        elif split(before[path]) != split(after[path]):
            old, new = split(before[path]), split(after[path])
            changes[path] = "+".join(k for i, k in enumerate(("mode", "content"))
                                     if old[i] != new[i])
    return changes


def _paths(kind, left, right, old, current):
    before = old.get(left)
    if before is None or digest(before) != left:
        return None
    after = current[right]
    if kind == "executable":
        def artifact(value):
            name, mode, sha = value
            return {name: f"{mode}:{sha}"}
        before, after = artifact(before), artifact(after)
    if kind == "generated":
        before, after = ({k: ":" + v for k, v in items.items()} for items in (before, after))
    return input_diff(before, after)


def describe_misses(misses, previous, details, old, current):
    """Bind explanations to the candidate actually consumed. Never authorize a hit."""
    groups, compared = {}, {}
    for name, reason in misses.items():
        candidate = previous.get(name, {})
        prior = candidate.get("details")
        for kind in reason.split("+"):
            paths = {_REGISTRY: "policy_or_rows"} if kind == "manifest" else {}
            if kind in {"shared", "sources", "executable", "generated"}:
                left, right = prior.get(kind), details[name][kind]
                try:
                    pair = (kind, left, right)
                    if pair not in compared:
                        compared[pair] = _paths(kind, left, right, old, current)
                    paths = compared[pair]
                except (AttributeError, IndexError, TypeError, ValueError):
                    paths = None
            key = (kind, digest(paths))
            group = groups.setdefault(key, {"cause": kind, "paths": paths, "targets": {}})
            group["targets"][name] = candidate.get("origin")
    return list(groups.values())


def store_path(root: Path, target_dir: Path) -> Path | None:
    if (os.environ.get("LAY_RESOURCE_GUARD_ACTIVE") != "1"
            or os.environ.get("LAY_RESOURCE_LEASE_HELD") != "1"):
        return None
    directory = Path.home() / ".cache/lay/test-evidence"
    directory.mkdir(mode=0o700, parents=True, exist_ok=True)
    metadata = directory.lstat()
    if not stat.S_ISDIR(metadata.st_mode) or metadata.st_uid != os.getuid() or metadata.st_mode & 0o077:
        raise ValueError("untrusted evidence directory")
    if sandbox_root(root) != root:
        # One last successful candidate per exclusive worker. All checkouts
        # consume the same slot, including focused invalidations and failures.
        return directory / "dedicated-20cpu-v1.json"
    return directory / (digest([str(root), str(target_dir)]) + ".json")


def take(path: Path, inventories=None) -> tuple[dict, str]:
    """Consume before discovery, so a failed or interrupted run cannot leave old proof."""
    try:
        info = path.lstat()
    except FileNotFoundError:
        return {}, "missing_record"
    if not stat.S_ISREG(info.st_mode) or info.st_uid != os.getuid():
        raise ValueError("untrusted evidence file")
    try:
        if info.st_mode & 0o077:
            return {}, "untrusted_permissions"
        data = path.read_bytes()
    finally:
        path.unlink()
    try:
        record = json.loads(data)
    except ValueError:
        return {}, "invalid_record"
    if not isinstance(record, dict) or record.get("schema") != "lay.unit-evidence.v1":
        return {}, "invalid_record"
    if record.pop("sha256", None) != digest(record) or record.get("verdict") != "PASS":
        return {}, "invalid_record"
    entries = record.get("targets")
    if not isinstance(entries, dict) or not all(
        isinstance(row, dict) and isinstance(row.get("origin"), str) and row["origin"]
        and isinstance(row.get("key"), str) for row in entries.values()
    ):
        return {}, "invalid_record"
    if inventories is not None and isinstance(record.get("inventories"), dict):
        inventories.update(record["inventories"])
    return entries, "missing_target"


def publish(path: Path, entries: dict, inventories=None) -> None:
    record = {"schema": "lay.unit-evidence.v1", "verdict": "PASS", "targets": entries}
    if inventories:
        record["inventories"] = inventories
    record["sha256"] = digest(record)
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as out:
        out.write(json.dumps(record, sort_keys=True).encode())
    os.replace(out.name, path)


def invalidate(root: Path, target_dir: Path, targets: set[str]) -> None:
    """A later full run must never hide an interrupted or failed focused check."""
    try:
        path = store_path(root, target_dir)
        if path:
            inventories = {}
            prior, _ = take(path, inventories)
            remaining = {name: row for name, row in prior.items() if name not in targets}
            if remaining:
                publish(path, remaining, inventories)
    except (OSError, ValueError) as error:
        raise ContractError(f"cannot invalidate overlapping unit results: {error}") from error


class Evidence:
    """One transaction, opened before Cargo discovery and sealed after a clean lane."""

    def __init__(self, root: Path, args):
        self.root = root
        self.path = None
        self.previous = {}
        self.keys = {}
        self.details = {}
        self.misses = {}
        self.old_inputs = {}
        self.current_inputs = {}
        self.reason = "fresh_requested"
        if args.action not in ("all", "correctness"):
            return
        try:
            path = store_path(root, args.target_dir)
            if path is None:
                self.reason = "independent_run"
                return
            previous, reason = take(path, self.old_inputs)
            if (args.action != "all" or not args.reuse_confirmed or args.observations_out is not None
                    or os.environ.get("CI") or os.environ.get("GITHUB_ACTIONS")):
                return
            self.files = inputs(root)
            self.target_dir = args.target_dir
            self.worker = environment()
            self.path = path
            if not os.environ.get("LAY_FORCE_FRESH"):
                self.previous = previous
                self.reason = reason
        except (ValueError, OSError, subprocess.SubprocessError):
            self.reason = "unverified_inputs"

    def prepare(self, manifest: dict, artifacts: dict, known: dict) -> None:
        if self.path is None:
            return
        if known["failures"]:
            self.path = None
            self.reason = "known_failures"
            return
        try:
            self.known = known
            self.keys = target_keys(self.root, manifest, artifacts, self.files, self.worker,
                                    target_dir=self.target_dir, known=known, diagnostics=self.details,
                                    inventories=self.current_inputs)
            for name in sorted(self.keys):
                if self.hit(name):
                    continue
                if name not in self.previous:
                    self.misses[name] = self.reason
                    continue
                prior = self.previous[name].get("details")
                changed = [key for key, value in self.details[name].items()
                           if isinstance(prior, dict) and prior.get(key) != value]
                self.misses[name] = "+".join(changed) or "key_changed"
        except (ValueError, OSError):
            self.path = None
            self.reason = "unknown_dependencies"

    def hit(self, target: str) -> bool:
        return target in self.keys and self.previous.get(target, {}).get("key") == self.keys[target]

    def explanations(self):
        return describe_misses(self.misses, self.previous, self.details,
                               self.old_inputs, self.current_inputs)

    def finish(self, manifest: dict, artifacts: dict, origin: str) -> dict:
        if self.path is None:
            return {}
        try:
            if (self.files != inputs(self.root) or self.worker != environment()
                    or self.keys != target_keys(self.root, manifest, artifacts, self.files, self.worker,
                                                target_dir=self.target_dir, known=self.known)):
                raise ContractError("test evidence inputs changed during verification")
        except (ValueError, OSError, subprocess.SubprocessError) as error:
            raise ContractError(f"unable to confirm test evidence inputs: {error}") from error
        return {name: {"origin": self.previous[name]["origin"] if self.hit(name) else origin,
                       "key": key, "details": self.details[name]}
                for name, key in self.keys.items()}
