class TouchmouseAgent < Formula
  desc "TouchMouse desktop agent: LAN remote input for macOS and Linux"
  homepage "https://github.com/DuRunzhe/touchmouse-agent"
  version "0.0.1"
  license "MIT"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/DuRunzhe/touchmouse-agent/releases/download/v#{version}/touchmouse-agent-aarch64-apple-darwin.tar.gz"
      sha256 "597e4c3f5446a69a2997b8bd1d466fb5a8aff583f174fd39385d98f5f59d5edb"
    else
      url "https://github.com/DuRunzhe/touchmouse-agent/releases/download/v#{version}/touchmouse-agent-x86_64-apple-darwin.tar.gz"
      sha256 "7b991ae0a2baf08739a3f5d3d3531a9a413c18ae45d70f9cb552bee4f6674c95"
    end
  end

  on_linux do
    if Hardware::CPU.arm?
      url "https://github.com/DuRunzhe/touchmouse-agent/releases/download/v#{version}/touchmouse-agent-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "82284347ff6326578748e0c1cb19cae37e739faed47afdb36ce98bf1fccbf8ed"
    else
      url "https://github.com/DuRunzhe/touchmouse-agent/releases/download/v#{version}/touchmouse-agent-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "8e233a931cde788a60c6aac886fa43075a12e230296dde1c1ede3eb722a8d7c3"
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
