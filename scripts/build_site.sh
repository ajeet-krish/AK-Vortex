#!/usr/bin/env bash
# Build the report SPA into web/dist and sync it into docs/.
#
# docs/ is the GitHub Pages root: generated output (index.html, assets/, fonts)
# is replaced on every build while authored markdown (docs/*.md) is preserved.
# Source binaries live in web/public/assets; docs/assets is their committed
# mirror. Never hand-edit generated files under docs/.
set -euo pipefail
cd "$(dirname "$0")/.."

ROOT="$(pwd)"
WEB="$ROOT/web"
DIST="$WEB/dist"
DOCS="$ROOT/docs"

if ! command -v rsync >/dev/null 2>&1; then
  echo "rsync is required to sync web/dist into docs/" >&2
  exit 1
fi

if [ ! -d "$WEB/node_modules" ]; then
  echo "web/node_modules missing; running npm ci"
  (cd "$WEB" && npm ci)
fi

echo "building web SPA into web/dist"
(cd "$WEB" && npm run build)

if [ ! -f "$DIST/index.html" ]; then
  echo "vite build did not produce $DIST/index.html" >&2
  exit 1
fi

before=$(find "$DOCS" -maxdepth 1 -type f -name '*.md' | wc -l | tr -d ' ')
rsync -a --delete --exclude='*.md' "$DIST/" "$DOCS/"
after=$(find "$DOCS" -maxdepth 1 -type f -name '*.md' | wc -l | tr -d ' ')
if [ "$before" != "$after" ]; then
  echo "authored markdown count changed during sync: $before -> $after" >&2
  exit 1
fi

index_bundles=$(find "$DOCS/assets" -maxdepth 1 -type f -name 'index-*.js' | wc -l | tr -d ' ')
if [ "$index_bundles" != "1" ]; then
  echo "expected exactly one index-*.js in docs/assets, found $index_bundles" >&2
  exit 1
fi
if ! grep -q "$(basename "$(find "$DOCS/assets" -maxdepth 1 -type f -name 'index-*.js' | head -1)")" "$DOCS/index.html"; then
  echo "docs/index.html does not reference the current index bundle" >&2
  exit 1
fi

generated=$(find "$DOCS" -mindepth 1 -maxdepth 1 ! -name '*.md' | wc -l | tr -d ' ')
echo "synced web/dist -> docs (markdown preserved: $after, index bundles: $index_bundles, generated top-level entries: $generated)"
