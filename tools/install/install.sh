#!/bin/sh
set -eu
umask 077
export LC_ALL=C
fail() { printf '%s\n' "$1" >&2; exit 1; }
[ "$#" = 2 ] || fail 'Usage: sh install.sh FILE_OR_HTTPS_URL TRUSTED_SHA256'
src=$1
case $2 in *[!0-9a-fA-F]*) fail 'Invalid SHA256';; esac
[ "${#2}" = 64 ] || fail 'Expected 64 hex digits for SHA256'
expected=$(printf '%s' "$2" | tr A-F a-f)
os=$(uname -s)
arch=$(uname -m)
case "$os:$arch" in
    Linux:x86_64) header='7f454c460201*3e00' ;;
    Linux:aarch64) header='7f454c460201*b700' ;;
    Darwin:x86_64) header='cffaedfe07000001*' ;;
    Darwin:arm64) header='cffaedfe0c000001*' ;;
    *) fail "Unsupported platform: $os/$arch" ;;
esac
case $HOME in /?*) ;; *) fail 'Expected an absolute user HOME';; esac
bin=$HOME/.local/bin
for d in "$HOME/.local" "$bin"; do
    [ ! -L "$d" ] || fail "Refusing symlink: $d"
    mkdir -p "$d"
done
target=$bin/livwerk
if [ -e "$target" ] || [ -L "$target" ]; then fail "Already exists: $target"; fi
tmp=$(mktemp -d "$bin/.livwerk.XXXXXXXX")
file=$tmp/livwerk
trap 'rm -f "$file"; rmdir "$tmp"' EXIT
trap 'exit 1' HUP INT TERM
case $src in
    https://?*) curl -q --fail --silent --show-error --location --proto '=https' --proto-redir '=https' --output "$file" -- "$src" ;;
    *://*) fail 'Only HTTPS URLs are supported' ;;
    *) [ -f "$src" ] || fail 'Expected a local regular file'; cat < "$src" > "$file" ;;
esac
if command -v sha256sum >/dev/null; then
    digest=$(sha256sum < "$file")
else
    digest=$(shasum -a 256 < "$file")
fi
[ "${digest%% *}" = "$expected" ] || fail 'SHA256 mismatch'
bytes=$(od -An -v -tx1 -N20 "$file" | tr -d '[:space:]')
case $bytes in $header) ;; *) fail "Expected native $os/$arch binary";; esac
chmod 700 "$file"
if [ "$os" = Linux ]; then ln -T "$file" "$target"; else ln -h "$file" "$target"; fi
printf 'Installed: %s\n' "$target"
