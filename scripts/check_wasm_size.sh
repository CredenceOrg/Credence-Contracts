#!/usr/bin/env bash
# check_wasm_size.sh - verify each contract wasm file is under its size budget.
#
# Budgets are read from scripts/wasm-size-budget.toml (per-contract limits with
# a default_kb fallback). Pass a single positional argument to override all
# limits for a one-off check, e.g. ./scripts/check_wasm_size.sh 60
#
# GATED_FILE mode (issue #1742)
# ─────────────────────────────
# When the GATED_FILE environment variable is set to the path of a package list
# (e.g. scripts/ci-gated-packages.txt), the script additionally verifies that
# every *contract* crate in that list (crate-type contains cdylib) has produced
# a .wasm artifact in WASM_DIR.  A missing artifact causes a non-zero exit even
# if no existing .wasm files exceed their size budget.
#
# This catches silent failures where a crate rename or a build flag change
# produces no .wasm output but the script previously exited 0.
#
# Example:
#   GATED_FILE=scripts/ci-gated-packages.txt \
#   WASM_DIR=target/wasm32v1-none/release \
#   bash scripts/check_wasm_size.sh
#
# Default behaviour (GATED_FILE unset) is fully backward compatible.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
BUDGET_FILE="${WASM_BUDGET_FILE:-$SCRIPT_DIR/wasm-size-budget.toml}"
# Allow the caller to override the WASM output directory.  The default is the
# legacy wasm32-unknown-unknown path; CI passes wasm32v1-none's path via the
# WASM_DIR env variable when building with the current Soroban/Stellar tooling.
WASM_DIR="${WASM_DIR:-$REPO_ROOT/target/wasm32-unknown-unknown/release}"
GLOBAL_OVERRIDE_KB="${1:-}"
GATED_FILE="${GATED_FILE:-}"

read_default_kb() {
  if [[ -n "$GLOBAL_OVERRIDE_KB" ]]; then
    echo "$GLOBAL_OVERRIDE_KB"
    return
  fi
  if [[ -f "$BUDGET_FILE" ]]; then
    local val
    val=$(grep -E '^default_kb[[:space:]]*=' "$BUDGET_FILE" | head -1 | sed -E 's/.*=[[:space:]]*([0-9]+).*/\1/')
    if [[ -n "$val" ]]; then
      echo "$val"
      return
    fi
  fi
  echo "64"
}

get_contract_limit_kb() {
  local contract="$1"
  local default_kb="$2"

  if [[ -n "$GLOBAL_OVERRIDE_KB" ]]; then
    echo "$GLOBAL_OVERRIDE_KB"
    return
  fi

  if [[ ! -f "$BUDGET_FILE" ]]; then
    echo "$default_kb"
    return
  fi

  local limit
  # Entries are written as `name = 64` (with spaces), so compare the whole
  # assignment rather than $1 of a whitespace-split line.
  limit=$(awk -v name="$contract" '
    /^\[contracts\]/ { in_section=1; next }
    /^\[/ { in_section=0 }
    in_section {
      line = $0
      sub(/#.*/, "", line)
      gsub(/[[:space:]]/, "", line)
      split(line, parts, "=")
      if (parts[1] == name && parts[2] ~ /^[0-9]+$/) {
        print parts[2]
        exit
      }
    }
  ' "$BUDGET_FILE")

  if [[ -n "$limit" ]]; then
    echo "$limit"
  else
    echo "$default_kb"
  fi
}

# ─────────────────────────────────────────────────────────────────────────────
# manifest_metadata: print "<package_name>\t<cdylib:0|1>\t<wasm_name>" for a
# manifest.  wasm_name is the explicit [lib].name when set, otherwise the
# package name with hyphens replaced by underscores (Cargo's default).
# Exits non-zero when the manifest has no [package] name.
# ─────────────────────────────────────────────────────────────────────────────
manifest_metadata() {
  awk '
    function trim(v) {
      gsub(/^[[:space:]]+|[[:space:]]+$/, "", v)
      return v
    }
    function unquote(v) {
      v = trim(v)
      sub(/[[:space:]]*#.*$/, "", v)
      v = trim(v)
      first = substr(v, 1, 1)
      last = substr(v, length(v), 1)
      if ((first == "\"" && last == "\"") || (first == "\047" && last == "\047")) {
        v = substr(v, 2, length(v) - 2)
      }
      return v
    }
    BEGIN { section = ""; pkg = ""; libname = ""; cdylib = 0 }
    {
      line = $0
      if (line ~ /^[[:space:]]*#/ || line ~ /^[[:space:]]*$/) next
      if (line ~ /^[[:space:]]*\[/) {
        if (line ~ /^[[:space:]]*\[package\]/) section = "package"
        else if (line ~ /^[[:space:]]*\[lib\]/) section = "lib"
        else section = ""
        next
      }
      if (section == "package") {
        if (line ~ /^[[:space:]]*name[[:space:]]*=/) {
          val = line
          sub(/^[^=]*=[[:space:]]*/, "", val)
          pkg = unquote(val)
        }
      } else if (section == "lib") {
        if (line ~ /^[[:space:]]*name[[:space:]]*=/) {
          val = line
          sub(/^[^=]*=[[:space:]]*/, "", val)
          libname = unquote(val)
        } else if (line ~ /^[[:space:]]*crate-type[[:space:]]*=/) {
          if (line ~ /cdylib/) cdylib = 1
        }
      }
    }
    END {
      if (pkg == "") exit 1
      if (cdylib && libname == "") {
        libname = pkg
        gsub(/-/, "_", libname)
      }
      printf "%s\t%d\t%s\n", pkg, cdylib, libname
    }
  ' "$1"
}

# ─────────────────────────────────────────────────────────────────────────────
# find_package_manifest: print the path of the Cargo.toml whose [package] name
# is $1.  Gated entries are package names, which can differ from directory
# names (e.g. credence_arbitration lives in contracts/arbitration).  Scans the
# manifests under contracts/ and crates/.  Returns 1 when not found.
# ─────────────────────────────────────────────────────────────────────────────
find_package_manifest() {
  local pkg="$1" search_dir manifest meta name
  for search_dir in "$REPO_ROOT/contracts" "$REPO_ROOT/crates"; do
    [[ -d "$search_dir" ]] || continue
    while IFS= read -r manifest; do
      meta="$(manifest_metadata "$manifest" 2>/dev/null)" || continue
      name="${meta%%$'\t'*}"
      if [[ "$name" == "$pkg" ]]; then
        printf '%s\n' "$manifest"
        return 0
      fi
    done < <(find "$search_dir" -type f -name Cargo.toml 2>/dev/null | sort)
  done
  return 1
}

DEFAULT_KB="$(read_default_kb)"
echo "Checking wasm size budgets (default ${DEFAULT_KB}KB; config: ${BUDGET_FILE})"

# ─────────────────────────────────────────────────────────────────────────────
# GATED_FILE mode: check that every gated contract crate has a .wasm artifact.
# ─────────────────────────────────────────────────────────────────────────────
failed=0

if [[ -n "$GATED_FILE" ]]; then
  if [[ ! -f "$GATED_FILE" ]]; then
    echo "[ERROR] GATED_FILE not found: ${GATED_FILE}"
    exit 1
  fi

  echo "GATED_FILE mode: verifying expected wasm artifacts from ${GATED_FILE}"

  while IFS= read -r pkg || [[ -n "$pkg" ]]; do
    # Strip comments and blank lines (same logic as contracts-ci.yml).
    [[ "$pkg" =~ ^[[:space:]]*# ]] && continue
    [[ -z "${pkg// }" ]] && continue

    # Resolve the package name to its manifest.  Gated entries are [package]
    # names, so do not assume the directory name matches.
    manifest="$(find_package_manifest "$pkg" || true)"
    if [[ -z "$manifest" ]]; then
      echo "[SKIP] ${pkg}: not a cdylib contract crate"
      continue
    fi

    meta="$(manifest_metadata "$manifest")"
    is_cdylib="$(printf '%s\n' "$meta" | cut -f2)"
    # Only check crates that actually produce a deployable wasm (cdylib).
    if [[ "$is_cdylib" != "1" ]]; then
      echo "[SKIP] ${pkg}: not a cdylib contract crate"
      continue
    fi

    # Wasm artifact name: explicit [lib].name when set, otherwise the package
    # name with hyphens replaced by underscores (Cargo's default).
    wasm_name="$(printf '%s\n' "$meta" | cut -f3)"
    expected_wasm="$WASM_DIR/${wasm_name}.wasm"

    if [[ ! -f "$expected_wasm" ]]; then
      echo "[MISSING] ${pkg}: expected wasm not found at ${expected_wasm}"
      failed=1
    else
      echo "[FOUND]   ${pkg}: wasm artifact present at ${expected_wasm}"
    fi
  done < "$GATED_FILE"

  if (( failed != 0 )); then
    echo "[ERROR] One or more gated contracts have no wasm artifact in ${WASM_DIR}/"
    exit 1
  fi
fi

# ─────────────────────────────────────────────────────────────────────────────
# Default mode: check sizes of all existing .wasm files.
# ─────────────────────────────────────────────────────────────────────────────
shopt -s nullglob
wasm_files=("$WASM_DIR"/*.wasm)
if [ ${#wasm_files[@]} -eq 0 ]; then
  echo "[ERROR] No wasm files found in ${WASM_DIR}/"
  exit 1
fi

for wasm in "${wasm_files[@]}"; do
  contract="$(basename "$wasm" .wasm)"
  limit_kb="$(get_contract_limit_kb "$contract" "$DEFAULT_KB")"
  limit_bytes=$((limit_kb * 1024))
  size=$(wc -c < "$wasm")
  size_kb=$((size / 1024))

  if (( size > limit_bytes )); then
    echo "[FAIL] ${contract}: ${size_kb}KB (${size} bytes) exceeds limit of ${limit_kb}KB"
    failed=1
  else
    echo "[PASS] ${contract}: ${size_kb}KB (${size} bytes) within limit of ${limit_kb}KB"
  fi
done

if (( failed != 0 )); then
  exit 1
fi

exit 0
