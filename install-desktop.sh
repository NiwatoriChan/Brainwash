#!/usr/bin/env bash
# install-desktop.sh - Build Brainwash release binary and install Linux launcher
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "${SCRIPT_DIR}"

echo "Building Brainwash release binary..."
if [[ -n "${IN_NIX_SHELL:-}" ]] || command -v cargo >/dev/null 2>&1; then
    cargo build --release -p mybrain-app --bin brainwash
else
    nix-shell --run "cargo build --release -p mybrain-app --bin brainwash"
fi

BIN_DIR="${HOME}/.local/bin"
APP_DIR="${HOME}/.local/share/applications"
mkdir -p "${BIN_DIR}" "${APP_DIR}"

cat > "${BIN_DIR}/brainwash" <<EOF
#!/usr/bin/env bash
exec "${SCRIPT_DIR}/run.sh" "\$@"
EOF
chmod +x "${BIN_DIR}/brainwash"

cat > "${APP_DIR}/brainwash.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Brainwash
Comment=Local-first personal knowledge base and graph
Exec=${BIN_DIR}/brainwash %F
Terminal=false
Categories=Office;Utility;TextEditor;
StartupWMClass=Brainwash
EOF

echo "Installed wrapper:       ${BIN_DIR}/brainwash"
echo "Installed desktop entry: ${APP_DIR}/brainwash.desktop"
echo "Launch Brainwash from your app menu or run: brainwash"
