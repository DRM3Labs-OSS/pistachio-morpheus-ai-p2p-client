# Homebrew Cask for the native Pistachio.app macOS desktop app.
# Updated automatically on each GitHub Release via scripts/generate-homebrew.sh.
#
# Install directly from a tap repo (e.g. DRM3Labs-OSS/homebrew-tap):
#   brew install --cask drm3labs-oss/tap/pistachio
cask "pistachio" do
  arch arm: "arm64", intel: "x86_64"

  version "1.1.0"
  sha256 arm:   "REPLACE_WITH_SHA256_DMG_ARM64",
         intel: "REPLACE_WITH_SHA256_DMG_X86_64"

  url "https://github.com/DRM3Labs-OSS/pistachio-morpheus-ai-p2p-client/releases/download/v#{version}/Pistachio-v#{version}-macos-#{arch}.dmg"
  name "Pistachio"
  desc "Open-source Morpheus P2P AI desktop client, OpenAI/Anthropic gateway, and provider node"
  homepage "https://github.com/DRM3Labs-OSS/pistachio-morpheus-ai-p2p-client"

  depends_on macos: ">= :ventura"

  app "Pistachio.app"

  zap trash: [
    "~/Library/Logs/Pistachio",
    "~/Library/Preferences/io.pistachio.desktop.plist",
  ]
end
