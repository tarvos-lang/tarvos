#!/usr/bin/env bash
set -euo pipefail

repository="${TARVOS_REPOSITORY:-tarvos-lang/tarvos}"
version="${TARVOS_VERSION:-v2.4.0}"
asset="tarvos-linux-x86_64"
bin_dir="${HOME}/.tarvos/bin"
destination="${bin_dir}/tarvos"

if [[ "$(uname -s)" != "Linux" || "$(uname -m)" != "x86_64" ]]; then
    echo "Tarvos v2.4.0 installer supports Linux x86_64 only." >&2
    exit 1
fi

if [[ "$version" == "latest" ]]; then
    base="https://github.com/${repository}/releases/latest/download"
else
    base="https://github.com/${repository}/releases/download/${version}"
fi

mkdir -p "$bin_dir"
temporary="$(mktemp "${destination}.XXXXXX")"
checksum="${temporary}.sha256"
trap 'rm -f "$temporary" "$checksum"' EXIT

curl --proto '=https' --tlsv1.2 --fail --location --silent --show-error --connect-timeout 15 --retry 2 \
    "${base}/${asset}" --output "$temporary"
curl --proto '=https' --tlsv1.2 --fail --location --silent --show-error --connect-timeout 15 --retry 2 \
    "${base}/${asset}.sha256" --output "$checksum"

expected="$(awk '{print tolower($1)}' "$checksum")"
if command -v sha256sum >/dev/null 2>&1; then
    actual="$(sha256sum "$temporary" | awk '{print tolower($1)}')"
elif command -v shasum >/dev/null 2>&1; then
    actual="$(shasum -a 256 "$temporary" | awk '{print tolower($1)}')"
else
    echo "Tarvos needs sha256sum or shasum to verify the download." >&2
    exit 1
fi
if [[ -z "$expected" || "$expected" != "$actual" ]]; then
    echo "Tarvos checksum verification failed; refusing to install." >&2
    exit 1
fi

install -m 0755 "$temporary" "$destination"

profile="${HOME}/.profile"
case "${SHELL##*/}" in
    bash)
        if [[ -f "${HOME}/.bash_profile" ]]; then
            profile="${HOME}/.bash_profile"
        fi
        ;;
    zsh)
        profile="${ZDOTDIR:-${HOME}}/.zshrc"
        ;;
esac
path_line="export PATH=\"${bin_dir}:\$PATH\""
if ! grep -Fqx "$path_line" "$profile" 2>/dev/null; then
    printf '\n# Tarvos user-local CLI\n%s\n' "$path_line" >> "$profile"
fi

echo "Tarvos ${version} installed at ${destination}"
echo "Open a new terminal or run: export PATH=\"${bin_dir}:\$PATH\""
