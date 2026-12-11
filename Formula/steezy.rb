class Steezy < Formula
  desc "Native Rust + wgpu GPU-accelerated terminal multiplexer with reactive WGSL shaders and Hivemind mode"
  homepage "https://github.com/jrh89/steezy"
  url "https://github.com/jrh89/steezy/archive/refs/tags/v0.1.0.tar.gz"
  license "MIT"
  head "https://github.com/jrh89/steezy.git", branch: "master"

  depends_on "rust" => :build

  def install
    system "cargo", "install", *std_cargo_args
  end

  test do
    assert_match "No active steezy sessions.", shell_output("#{bin}/steezy --sessions")
  end
end
