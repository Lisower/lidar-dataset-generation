param([switch]$SkipCargo)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path "$PSScriptRoot/../..").Path
$dest = "$repo/target/LiDAR-Suite"
if (!$SkipCargo) {
    cargo build --manifest-path "$repo/Cargo.toml" --no-default-features -p lidar-dataset-runner -p lidar-studio --config profile.dev.package.lidar-studio.opt-level=2 --config profile.dev.package.lidar-simulator.opt-level=3 --config profile.dev.package.lidar-dataset-runner.opt-level=3 --config profile.dev.package.terrains-generator.opt-level=2 --config profile.dev.package.plants-generator.opt-level=2 --config profile.dev.package.buildings-generator.opt-level=2 --config profile.dev.package.landscapes-generator.opt-level=2 --config profile.dev.package.generation-core.opt-level=2
    if ($LASTEXITCODE) { throw 'Cargo build failed' }
}
& "$repo/crates/lidar-dataset-runner/portable/build.ps1" -SkipCargo
New-Item -ItemType Directory -Force "$dest/bin","$dest/buildings-generator/assets/fonts" | Out-Null
Copy-Item "$repo/target/debug/lidar-studio.exe" "$dest/LiDAR-Studio.exe" -Force
Copy-Item "$repo/target/LiDAR/LiDAR-Runner.exe" "$dest/" -Force
Copy-Item "$repo/target/LiDAR/bin/lidar-batch.exe" "$dest/bin/" -Force
Copy-Item "$repo/crates/buildings-generator/assets/fonts/Roboto-Regular.ttf" "$dest/buildings-generator/assets/fonts/" -Force
Copy-Item "$PSScriptRoot/README.md" "$dest/" -Force
if (!(Test-Path "$dest/presets")) { Copy-Item "$repo/presets" "$dest/presets" -Recurse }
Write-Output "$dest/LiDAR-Studio.exe"
