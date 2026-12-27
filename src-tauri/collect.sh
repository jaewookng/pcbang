#!/bin/sh
# Collects what the installer ships beside the window: the guard, and Python with the server for a home where the counter
# runs on one of the PCs. Needs uv and Rust. Runs on Windows, because the copy of Python that it fetches compiles the
# server at the end.
set -e
cd "$(dirname "$0")"
version=3.15.3
sum=7a81e95e5d28752c0a22b3eb6511738ce22749c78d58785bcd41678477b1be50 # from the release page on python.org

cargo build --release -p pcbang-guard
mkdir -p binaries
cp target/release/pcbang-guard.exe binaries/pcbang-guard-x86_64-pc-windows-msvc.exe # the name that Tauri looks for

rm -rf server
mkdir server
curl -sSf -o server/python.zip "https://www.python.org/ftp/python/$version/python-$version-embed-amd64.zip"
echo "$sum  server/python.zip" | sha256sum -c -
uv run --quiet --no-project python -m zipfile -e server/python.zip server
rm server/python.zip
# Where this Python looks for modules. It ignores every other Python on the PC.
printf 'python315.zip\n.\npackages\n' > server/python315._pth

uv export --quiet --frozen --no-dev --no-emit-project --project ../server -o server/requirements.txt
uv pip install --quiet --only-binary :all: --python-version 3.15 --python-platform x86_64-pc-windows-msvc \
  --target server/packages -r server/requirements.txt
cp -r ../server/pcbang server/packages/
rm -rf server/requirements.txt server/packages/bin server/packages/pcbang/__pycache__

# The counter cannot write into this folder on the PC, so the compiled files come along.
server/python.exe -m compileall -q --invalidation-mode unchecked-hash server/packages
echo "The guard and the server are in src-tauri/binaries and src-tauri/server"
