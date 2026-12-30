$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$env:CARGO_TARGET_DIR = Join-Path $PSScriptRoot 'target'
cargo build --locked --release
if ($LASTEXITCODE) {throw 'Build failed'}
cargo run --locked --release --example motion
if ($LASTEXITCODE) {throw 'Cursor generation failed'}
$out = 'target/release'
foreach ($name in 'wallpapers','assets','cursors') {
    New-Item -ItemType Directory -Force "$out/$name" | Out-Null
}
Copy-Item landscapes/*.png "$out/wallpapers/"
Copy-Item landscapes/0.png "$out/wallpapers/new-year-2027.png"
Copy-Item landscapes/*.png "$out/assets/"
foreach ($i in 0..9) {
    $dir = "spectrum-$i"
    New-Item -ItemType Directory -Force "$out/cursors/$dir" | Out-Null
    Copy-Item "cursor-art/$dir/*","cursor-motion/$dir/*" "$out/cursors/$dir/"
}
Write-Output 'Ready: target/release/spectrum.exe'
