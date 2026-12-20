param([switch]$SkipCargo)
$ErrorActionPreference='Stop'
$repo=(Resolve-Path "$PSScriptRoot/../../..").Path
$dest="$repo\target\LiDAR"
if (!$SkipCargo) {
    cargo build --manifest-path "$repo/Cargo.toml" -p lidar-dataset-runner --no-default-features --bin lidar-batch --config profile.dev.package.lidar-simulator.opt-level=3 --config profile.dev.package.lidar-dataset-runner.opt-level=3 --config profile.dev.package.terrains-generator.opt-level=2 --config profile.dev.package.plants-generator.opt-level=2 --config profile.dev.package.buildings-generator.opt-level=2 --config profile.dev.package.landscapes-generator.opt-level=2 --config profile.dev.package.generation-core.opt-level=2
    if ($LASTEXITCODE) { throw 'Cargo build failed' }
}
New-Item -ItemType Directory -Force "$dest/bin" | Out-Null
Copy-Item "$repo/target/debug/lidar-batch.exe" "$dest/bin/" -Force
if (!(Test-Path "$dest/presets")) { Copy-Item "$repo/presets" "$dest/presets" -Recurse }
& "$env:WINDIR/Microsoft.NET/Framework64/v4.0.30319/csc.exe" /nologo /codepage:65001 /target:winexe /r:System.Windows.Forms.dll /r:System.Drawing.dll /r:System.Web.Extensions.dll "/win32icon:$repo\crates\lidar-dataset-runner\icons\icon.ico" "/out:$dest\LiDAR-Runner.exe" "$PSScriptRoot\Runner.cs"
if ($LASTEXITCODE) { throw 'Windows build failed' }
Write-Output "$dest\LiDAR-Runner.exe"
