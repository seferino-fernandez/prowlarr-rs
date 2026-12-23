#!/usr/bin/env bash
set -euo pipefail

if [ "$#" -ne 3 ]; then
    echo "Usage: $0 <prowlarr|prowlarr-mcp> <version> <checksum-dir>" >&2
    exit 1
fi

bin="$1"
version="$2"
checksum_dir="$3"

case "$bin" in
    prowlarr)
        class_name="Prowlarr"
        desc="Prowlarr from the terminal"
        ;;
    prowlarr-mcp)
        class_name="ProwlarrMcp"
        desc="MCP server exposing the Prowlarr API"
        ;;
    *)
        echo "Unsupported binary: $bin (expected prowlarr or prowlarr-mcp)" >&2
        exit 1
        ;;
esac

read_sha256() {
    local target="$1"
    local file="${checksum_dir}/${bin}-${target}.sha256"
    if [ ! -f "$file" ]; then
        echo "Missing checksum file: $file" >&2
        exit 1
    fi
    local sha
    sha="$(awk '{print $1; exit}' "$file")"
    if [[ ! "$sha" =~ ^[0-9a-f]{64}$ ]]; then
        echo "Invalid SHA-256 in $file: $sha" >&2
        exit 1
    fi
    printf '%s' "$sha"
}

repo="https://github.com/seferino-fernandez/prowlarr-rs"
base_url="${repo}/releases/download/v${version}"

macos_arm_sha="$(read_sha256 aarch64-apple-darwin)"
macos_intel_sha="$(read_sha256 x86_64-apple-darwin)"
linux_arm_sha="$(read_sha256 aarch64-unknown-linux-gnu)"
linux_intel_sha="$(read_sha256 x86_64-unknown-linux-gnu)"

cat <<EOF
class ${class_name} < Formula
  desc "${desc}"
  homepage "${repo}"
  version "${version}"
  license "MIT"

  on_macos do
    on_arm do
      url "${base_url}/${bin}-aarch64-apple-darwin.tar.gz"
      sha256 "${macos_arm_sha}"
    end

    on_intel do
      url "${base_url}/${bin}-x86_64-apple-darwin.tar.gz"
      sha256 "${macos_intel_sha}"
    end
  end

  on_linux do
    on_arm do
      url "${base_url}/${bin}-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "${linux_arm_sha}"
    end

    on_intel do
      url "${base_url}/${bin}-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "${linux_intel_sha}"
    end
  end

  def install
    bin.install "${bin}"
    generate_completions_from_executable(bin/"${bin}", "completions")
    system bin/"${bin}", "man", buildpath/"man"
    man1.install Dir[buildpath/"man/*.1"]
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/${bin} --version")
  end
end
EOF
