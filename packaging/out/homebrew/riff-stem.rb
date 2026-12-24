class RiffStem < Formula
  desc "Agent-first CLI that splits songs into stems"
  homepage "https://github.com/ngtongsheng/riff-stem"
  version "0.1.0"
  license any_of: ["MIT", "Apache-2.0"]

  depends_on "deno"
  depends_on "yt-dlp"

  on_macos do
    depends_on arch: :arm64

    url "https://github.com/ngtongsheng/riff-stem/releases/download/v0.1.0/riff-stem-packaged-aarch64-apple-darwin.tar.gz"
    sha256 "dde7da98c39e5725c9fe79c9016d443101e3a9b4808641864ff505d9022d4fc5"
  end

  on_linux do
    depends_on arch: :x86_64

    url "https://github.com/ngtongsheng/riff-stem/releases/download/v0.1.0/riff-stem-packaged-x86_64-unknown-linux-gnu.tar.gz"
    sha256 "d20b76ca8c52d6507cf7458269286cacf3e652808ee0f2652bac927913e3e4a2"
  end

  def install
    bin.install "riff-stem"
    pkgshare.install "SKILL.md"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/riff-stem --version")
  end
end
