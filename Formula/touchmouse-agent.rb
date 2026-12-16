class TouchmouseAgent < Formula
  desc "TouchMouse desktop agent: LAN remote input for macOS and Linux"
  homepage "https://github.com/DuRunzhe/touchmouse-agent"
  version "0.0.1"
  license "MIT"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/DuRunzhe/touchmouse-agent/releases/download/v#{version}/touchmouse-agent-aarch64-apple-darwin.tar.gz"
      sha256 "SHA256_ARM_MAC"
    else
      url "https://github.com/DuRunzhe/touchmouse-agent/releases/download/v#{version}/touchmouse-agent-x86_64-apple-darwin.tar.gz"
      sha256 "SHA256_X64_MAC"
    end
  end

  on_linux do
    if Hardware::CPU.arm?
      url "https://github.com/DuRunzhe/touchmouse-agent/releases/download/v#{version}/touchmouse-agent-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "SHA256_ARM_LINUX"
    else
      url "https://github.com/DuRunzhe/touchmouse-agent/releases/download/v#{version}/touchmouse-agent-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "SHA256_X64_LINUX"
    end
  end

  def install
    bin.install "tm-agent"
    bin.install "tm-sim"
    if OS.linux?
      pkgshare.install "tm-tray.py"
      pkgshare.install "touchmouse.desktop"
    end
  end

  def caveats
    <<~EOS
      macOS: grant Accessibility access to TouchMouse / the terminal running
        tm-agent under System Settings -> Privacy & Security -> Accessibility.
      Linux: the tray script needs python3-gi and GTK 3; X11 needs DISPLAY,
        Wayland needs write access to /dev/uinput (see docs/linux.md).
    EOS
  end

  service do
    run [opt_bin/"tm-agent", "--no-qr"]
    keep_alive true
    log_path var/"log/touchmouse-agent.log"
    error_log_path var/"log/touchmouse-agent.log"
  end
end
