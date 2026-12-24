class Sstem < Formula
  desc "Agent-first CLI that splits songs into stems"
  homepage "https://github.com/ngtongsheng/sstem"
  version "{{version}}"
  license any_of: ["MIT", "Apache-2.0"]

  depends_on "deno"
  depends_on "yt-dlp"

  on_macos do
    depends_on arch: :arm64

    url "https://github.com/ngtongsheng/sstem/releases/download/v{{version}}/sstem-packaged-aarch64-apple-darwin.tar.gz"
    sha256 "{{sha256:aarch64-apple-darwin}}"
  end

  on_linux do
    depends_on arch: :x86_64

    url "https://github.com/ngtongsheng/sstem/releases/download/v{{version}}/sstem-packaged-x86_64-unknown-linux-gnu.tar.gz"
    sha256 "{{sha256:x86_64-unknown-linux-gnu}}"
  end

  def install
    bin.install "sstem"
    pkgshare.install "SKILL.md", "THIRD-PARTY-NOTICES.md"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/sstem --version")
  end
end
