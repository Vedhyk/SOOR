// Tests render the production URLs without downloading a release manifest.
import { mock } from "bun:test"
import { originForMode } from "../src/base"

const site = originForMode("production")
const download = (target: string) => site + "/download/" + target
mock.module("../src/release-data.json", () => ({
  default: {
    channel: "stable", version: "1.0.0",
    mac: download("macos-arm64-dmg"),
    windowsX64: download("windows-x64-setup"),
    windowsArm64: download("windows-arm64-setup"),
    windowsInstaller: site + "/install-windows.ps1",
    linuxInstaller: site + "/install-linux.sh",
    linuxCommand: "curl -fsSL " + site + "/install-linux.sh | sh",
    linuxX64: download("linux-x64"), linuxArm64: download("linux-arm64"),
    debX64: download("linux-x64-deb"), debArm64: download("linux-arm64-deb"),
    rpmX64: download("linux-x64-rpm"), rpmArm64: download("linux-arm64-rpm"),
    github: "https://github.com/mengkhy/SOOR/releases/tag/v1.0.0",
  },
}))
