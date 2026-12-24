# Builds the Android app (apps\tractionsim-android) into exe\TractionSim-<version>-<stamp>.apk,
# which git ignores:
#
#   powershell -ExecutionPolicy Bypass -File scripts\build-android.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\build-android.ps1 -Emulator
#
# -Emulator adds the x86_64 library, for the emulator on a PC. Without it the APK has
# arm64 only.
#
# Needs, besides Rust: a JDK 17, the Android SDK (platform 35, build-tools, NDK 27) and
# Gradle 8.9, found through JAVA_HOME, ANDROID_HOME and PATH, or in C:\Android (jdk,
# sdk, gradle-8.9); the Rust targets (rustup target add aarch64-linux-android
# x86_64-linux-android); and cargo-ndk (cargo install cargo-ndk).
# (From DecAero.)
param([switch]$Emulator)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

if (-not $env:JAVA_HOME -and (Test-Path 'C:\Android\jdk')) { $env:JAVA_HOME = 'C:\Android\jdk' }
if (-not $env:ANDROID_HOME -and (Test-Path 'C:\Android\sdk')) { $env:ANDROID_HOME = 'C:\Android\sdk' }
if (-not $env:ANDROID_HOME) { throw 'ANDROID_HOME is not set and C:\Android\sdk does not exist' }
if (-not $env:ANDROID_NDK_HOME) {
    $ndk = Get-ChildItem (Join-Path $env:ANDROID_HOME 'ndk') -Directory | Sort-Object Name | Select-Object -Last 1
    if (-not $ndk) { throw 'no NDK under ANDROID_HOME\ndk' }
    $env:ANDROID_NDK_HOME = $ndk.FullName
}

if (-not (Get-Command gradle -ErrorAction SilentlyContinue)) {
    if (Test-Path 'C:\Android\gradle-8.9\bin') { $env:PATH = "$env:PATH;C:\Android\gradle-8.9\bin" }
}
if (-not (Get-Command gradle -ErrorAction SilentlyContinue)) { throw 'gradle was not found' }

# When this copy was built: shown in the app (More, and the top bar before an
# input is started) and put in the APK's name and version code, so a new
# build is never mistaken for the last one and always installs over it.
$stamp = Get-Date -Format 'MMdd-HHmm'
$env:TRACTIONSIM_BUILD = $stamp
$number = [int]((Get-Date) - (Get-Date '2026-01-01')).TotalMinutes

# The Rust library, one per kind of processor, where Gradle picks them up.
$libs = Join-Path $root 'apps\tractionsim-android\android\app\src\main\jniLibs'
if (Test-Path $libs) { Remove-Item $libs -Recurse -Force }
$targets = @('-t', 'arm64-v8a')
if ($Emulator) { $targets += @('-t', 'x86_64') }
cargo ndk @targets --platform 26 -o $libs build --release -p tractionsim-android
if ($LASTEXITCODE -ne 0) { throw 'the Rust build failed' }

# The APK around it.
Push-Location (Join-Path $root 'apps\tractionsim-android\android')
try {
    gradle --no-daemon -q "-PbuildNumber=$number" "-PbuildStamp=$stamp" assembleRelease
    if ($LASTEXITCODE -ne 0) { throw 'the Gradle build failed' }
} finally {
    Pop-Location
}

$version = (Select-String -Path (Join-Path $root 'Cargo.toml') -Pattern '^version = "([0-9.]+)"').Matches[0].Groups[1].Value
$built = Join-Path $root 'apps\tractionsim-android\android\app\build\outputs\apk\release\app-release.apk'
New-Item -ItemType Directory -Force (Join-Path $root 'exe') | Out-Null
$name = if ($Emulator) { "TractionSim-$version-$stamp-with-x86_64.apk" } else { "TractionSim-$version-$stamp.apk" }
# Older builds would only be picked up by mistake.
Get-ChildItem (Join-Path $root 'exe') -Filter 'TractionSim-*.apk' | Remove-Item -Force
$apk = Join-Path $root "exe\$name"
Copy-Item $built $apk -Force
$item = Get-Item $apk
"{0}  {1:N1} MB  {2}" -f $item.FullName, ($item.Length / 1MB), (Get-FileHash $item.FullName -Algorithm SHA256).Hash
