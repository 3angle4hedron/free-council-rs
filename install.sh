#!/bin/sh
# Install free-council: the `free-council` binary (Rust -> ~/.local/bin), its Hermes plugin
# (in-app dashboard + desktop, no standalone app) and its agent skill
# (-> ~/.agents/skills/autonomous-ai-agents/free-council). Safe to run again; PREFIX overrides
# ~/.local; SKILLS_DIR overrides the skill directory; HERMES_PLUGIN_HOME overrides ~/.hermes.
#
# With Rust (cargo) it builds from this checkout. When cargo is missing or the build fails, it
# downloads the prebuilt Linux x86_64 binary of this version from the GitHub release and checks
# it against the release's SHA256SUMS before installing it.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
prefix=${PREFIX:-$HOME/.local}
skills_dir=${SKILLS_DIR:-$HOME/.agents/skills/autonomous-ai-agents/free-council}
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$here/Cargo.toml" | head -n 1)

prebuilt() {
  [ "$(uname -s)-$(uname -m)" = Linux-x86_64 ] || {
    echo "no prebuilt binary for $(uname -sm): install Rust (rustup.rs) and run again" >&2
    exit 1
  }
  command -v curl >/dev/null || { echo "missing: curl (or install Rust to build instead)" >&2; exit 1; }
  url="https://github.com/hunterlaidlawwork/free-council-rs/releases/download/v$version"
  dir=$(mktemp -d)
  trap 'rm -rf "$dir"' EXIT
  curl -fsSL -o "$dir/free-council-x86_64-linux" "$url/free-council-v$version-x86_64-linux"
  curl -fsSL -o "$dir/SHA256SUMS.txt" "$url/SHA256SUMS.txt"
  (cd "$dir" && grep ' free-council-v.*-x86_64-linux$' SHA256SUMS.txt | sha256sum -c -) >/dev/null || {
    echo "checksum mismatch: not installing" >&2
    exit 1
  }
  chmod 755 "$dir/free-council-x86_64-linux"
  bin="$dir/free-council-x86_64-linux"
}

if command -v cargo >/dev/null 2>&1; then
  if cargo build --release --locked --manifest-path "$here/Cargo.toml" --bin free-council; then
    bin="$here/target/release/free-council"
    [ -x "$bin" ] || bin="$(cargo metadata --format-version 1 --no-deps --manifest-path "$here/Cargo.toml" \
      | sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p')/release/free-council"
  elif [ "$(uname -s)-$(uname -m)" = Linux-x86_64 ] && command -v curl >/dev/null; then
    echo "the build failed: using the prebuilt binary of this version instead" >&2
    prebuilt
  else
    exit 1
  fi
else
  prebuilt
fi

mkdir -p "$prefix/bin" "$(dirname "$skills_dir")"
cp "$bin" "$prefix/bin/free-council"
chmod 755 "$prefix/bin/free-council"
rm -rf "$skills_dir"
cp -R "$here/skills/autonomous-ai-agents/free-council" "$skills_dir"
echo "installed: $prefix/bin/free-council ($version)"
echo "installed: $skills_dir"

# Hermes plugin — Free Council inside the official Hermes desktop & phone apps.
hermes_home=${HERMES_PLUGIN_HOME:-$HOME/.hermes}
plugin_src="$here/hermes"
if [ -f "$plugin_src/plugin.yaml" ]; then
  plugin_dst="$hermes_home/plugins/free-council"
  mkdir -p "$plugin_dst/dashboard/dist" "$plugin_dst/desktop" "$hermes_home/desktop-plugins/free-council"
  cp "$plugin_src/plugin.yaml" "$plugin_dst/"
  install -m644 "$plugin_src/__init__.py.in" "$plugin_dst/__init__.py"
  cp "$plugin_src/dashboard/manifest.json" "$plugin_dst/dashboard/"
  install -m644 "$plugin_src/dashboard/plugin_api.py.in" "$plugin_dst/dashboard/plugin_api.py"
  cp "$plugin_src/dashboard/dist/index.js" "$plugin_dst/dashboard/dist/index.js"
  cp "$plugin_src/desktop/plugin.js" "$plugin_dst/desktop/plugin.js"
  cp "$plugin_src/desktop/plugin.js" "$hermes_home/desktop-plugins/free-council/plugin.js"
  for pdir in "$hermes_home"/profiles/*/plugins; do
    [ -d "$(dirname "$pdir")" ] || continue
    mkdir -p "$pdir/free-council/dashboard/dist" "$pdir/free-council/desktop"
    cp "$plugin_src/plugin.yaml" "$pdir/free-council/"
    install -m644 "$plugin_src/__init__.py.in" "$pdir/free-council/__init__.py"
    cp "$plugin_src/dashboard/manifest.json" "$pdir/free-council/dashboard/"
    install -m644 "$plugin_src/dashboard/plugin_api.py.in" "$pdir/free-council/dashboard/plugin_api.py"
    cp "$plugin_src/dashboard/dist/index.js" "$pdir/free-council/dashboard/dist/index.js"
    cp "$plugin_src/desktop/plugin.js" "$pdir/free-council/desktop/plugin.js"
  done
  echo "installed plugin: $plugin_dst (+ desktop-plugins/free-council)"
  if command -v hermes >/dev/null 2>&1; then
    HERMES_HOME="$hermes_home" hermes plugins enable free-council >/dev/null 2>&1 || true
  fi
fi
echo "next: restart Hermes desktop/gateway to load the in-app Free Council plugin; no standalone app needed."
