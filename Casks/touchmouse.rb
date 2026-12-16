cask "touchmouse" do
  version "0.0.1"

  on_arm do
    url "https://github.com/DuRunzhe/touchmouse-agent/releases/download/v#{version}/touchmouse-agent-aarch64-apple-darwin.app.tar.gz"
    sha256 "SHA256_ARM_APP"
  end

  on_intel do
    url "https://github.com/DuRunzhe/touchmouse-agent/releases/download/v#{version}/touchmouse-agent-x86_64-apple-darwin.app.tar.gz"
    sha256 "SHA256_X64_APP"
  end

  name "TouchMouse"
  desc "Use your iPhone or iPad as a trackpad and mouse"
  homepage "https://github.com/DuRunzhe/touchmouse-agent"

  app "TouchMouse.app"
end
