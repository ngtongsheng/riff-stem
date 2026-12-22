class RiffStem < Formula
  desc "Agent-first CLI that splits songs into stems"
  homepage "https://github.com/ngtongsheng/riff-stem"
  version "{{version}}"
  license any_of: ["MIT", "Apache-2.0"]

  depends_on "deno"
  depends_on "yt-dlp"

  on_macos do
    depends_on arch: :arm64

    url "https://github.com/ngtongsheng/riff-stem/releases/download/v{{version}}/riff-stem-packaged-aarch64-apple-darwin.tar.gz"
    sha256 "{{sha256:aarch64-apple-darwin}}"
  end

  on_linux do
    depends_on arch: :x86_64

    url "https://github.com/ngtongsheng/riff-stem/releases/download/v{{version}}/riff-stem-packaged-x86_64-unknown-linux-gnu.tar.gz"
    sha256 "{{sha256:x86_64-unknown-linux-gnu}}"
  end

  def install
    bin.install "riff-stem"
    pkgshare.install "SKILL.md"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/riff-stem --version")
  end
end
