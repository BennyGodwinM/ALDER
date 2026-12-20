#!/usr/bin/env bash
# Build the whole Pages site into ./site: user guide (mdBook) at /book/, Gantt at /roadmap/.
set -euo pipefail
cd "$(dirname "$0")/.."
rm -rf site
mdbook build docs
mkdir -p site/brand
cp docs/brand/alder-wordmark-*.svg docs/brand/favicon/favicon.svg docs/brand/favicon/favicon.ico site/
cp docs/brand/alder-wordmark-*.svg site/brand/
python3 -I scripts/roadmap.py site/roadmap/index.html ${ROADMAP_REPO:+--repo "$ROADMAP_REPO"}
cat > site/index.html <<'HTML'
<!doctype html><meta charset="utf-8"><title>ALDER</title><link rel="icon" href="favicon.svg">
<meta http-equiv="refresh" content="0; url=book/"><a href="book/">ALDER user guide</a>
HTML
scripts/build-web.sh site
touch site/.nojekyll
