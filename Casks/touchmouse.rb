cask "touchmouse" do
  version "0.0.1"

  on_arm do
    url "https://github.com/DuRunzhe/touchmouse-agent/releases/download/v#{version}/touchmouse-agent-aarch64-apple-darwin.app.tar.gz"
    sha256 "00f981d0968f604d7af698b3d31288f51ce12df458fa974018c4349f090e9019"
  end

  on_intel do
    url "https://github.com/DuRunzhe/touchmouse-agent/releases/download/v#{version}/touchmouse-agent-x86_64-apple-darwin.app.tar.gz"
    sha256 "566ee2bad4a83347bbb112e64b13b95b73d3269e7c5aff02fbc23876e6cf5ec3"
  end

  name "TouchMouse"
  desc "Use your iPhone or iPad as a trackpad and mouse"
  homepage "https://github.com/DuRunzhe/touchmouse-agent"

  app "TouchMouse.app"
end
