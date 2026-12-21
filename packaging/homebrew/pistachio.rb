# Homebrew Formula for the Pistachio CLI & HTTP gateway.
# Updated automatically on each GitHub Release via scripts/generate-homebrew.sh.
#
# Install directly from a tap repo (e.g. DRM3Labs-OSS/homebrew-tap):
#   brew install drm3labs-oss/tap/pistachio
class Pistachio < Formula
  desc "Open-source Morpheus P2P AI inference gateway and compute provider node"
  homepage "https://github.com/DRM3Labs-OSS/pistachio-morpheus-ai-p2p-client"
  version "1.1.0"
  license "MIT"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/DRM3Labs-OSS/pistachio-morpheus-ai-p2p-client/releases/download/v#{version}/pistachio-v#{version}-aarch64-apple-darwin.tar.gz"
      sha256 "REPLACE_WITH_SHA256_MACOS_ARM64"
    else
      url "https://github.com/DRM3Labs-OSS/pistachio-morpheus-ai-p2p-client/releases/download/v#{version}/pistachio-v#{version}-x86_64-apple-darwin.tar.gz"
      sha256 "REPLACE_WITH_SHA256_MACOS_X86_64"
    end
  end

  on_linux do
    if Hardware::CPU.arm?
      url "https://github.com/DRM3Labs-OSS/pistachio-morpheus-ai-p2p-client/releases/download/v#{version}/pistachio-v#{version}-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "REPLACE_WITH_SHA256_LINUX_ARM64"
    else
      url "https://github.com/DRM3Labs-OSS/pistachio-morpheus-ai-p2p-client/releases/download/v#{version}/pistachio-v#{version}-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "REPLACE_WITH_SHA256_LINUX_X86_64"
    end
  end

  def install
    bin.install "pistachio"
  end

  def caveats
    <<~EOS
      Start the local Morpheus P2P AI gateway + embedded dashboard:
        pistachio serve

      Open http://127.0.0.1:19377 in your browser to generate or import a staking wallet.
    EOS
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/pistachio --version")
  end
end
