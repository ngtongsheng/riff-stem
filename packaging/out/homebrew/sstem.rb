class Sstem < Formula
  desc "Agent-first CLI that splits songs into stems"
  homepage "https://github.com/ngtongsheng/sstem"
  version "0.2.0"
  license any_of: ["MIT", "Apache-2.0"]

  depends_on "deno"
  depends_on "yt-dlp"

  on_macos do
    depends_on arch: :arm64

    url "https://github.com/ngtongsheng/sstem/releases/download/v0.2.0/sstem-packaged-aarch64-apple-darwin.tar.gz"
    sha256 "7326de3c47dc1dad5509c3def16cfd0057bb3af597db3f958c42eab65d4b1ae0"
  end

  on_linux do
    depends_on arch: :x86_64

    url "https://github.com/ngtongsheng/sstem/releases/download/v0.2.0/sstem-packaged-x86_64-unknown-linux-gnu.tar.gz"
    sha256 "495fbb487c4f3220799c3e022ab966f145b180b720f1d5c48578f1a9ad87e48c"
  end

  def install
    bin.install "sstem"
    pkgshare.install "SKILL.md", "THIRD-PARTY-NOTICES.md"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/sstem --version")
  end
end
