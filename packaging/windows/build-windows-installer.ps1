param(
    [string]$Version = "0.1.0-dev"
)

$ErrorActionPreference = "Stop"
$RepoRoot = Resolve-Path (Join-Path $PSScriptRoot "..\..")
$DistDir = Join-Path $RepoRoot "dist"

Write-Host "==> Building Webizen Browser $Version for Windows x64..."
Push-Location $RepoRoot
try {
    cargo build --release -p webizen-browser-app
    cargo build --release --manifest-path workers/chora-2d-worker/Cargo.toml

    New-Item -ItemType Directory -Force -Path $DistDir | Out-Null

    # 1. Portable Windows .zip bundle
    $ZipStage = Join-Path $DistDir "Webizen-Browser-$Version-windows-x64"
    if (Test-Path $ZipStage) { Remove-Item -Recurse -Force $ZipStage }
    New-Item -ItemType Directory -Force -Path $ZipStage | Out-Null

    Copy-Item (Join-Path $RepoRoot "target\release\webizen-browser.exe") $ZipStage
    Copy-Item (Join-Path $RepoRoot "workers\chora-2d-worker\target\release\chora-2d-worker.exe") $ZipStage
    Copy-Item (Join-Path $RepoRoot "LICENSE") $ZipStage
    Copy-Item (Join-Path $RepoRoot "packaging\icons\webizen-browser.svg") $ZipStage

    $ZipOut = Join-Path $DistDir "Webizen-Browser-$Version-windows-x64-portable.zip"
    if (Test-Path $ZipOut) { Remove-Item -Force $ZipOut }
    Compress-Archive -Path "$ZipStage\*" -DestinationPath $ZipOut
    Remove-Item -Recurse -Force $ZipStage
    Write-Host "==> Built Windows portable zip: $ZipOut"

    # 2. Native NSIS .exe installer (if makensis is available)
    $Makensis = Get-Command makensis -ErrorAction SilentlyContinue
    if ($Makensis) {
        & $Makensis.Source "/DAPP_VERSION=$Version" (Join-Path $RepoRoot "packaging\windows\webizen-browser.nsi")
        Write-Host "==> Built Windows NSIS installer: $DistDir\Webizen-Browser-$Version-windows-x64-setup.exe"
    } else {
        Write-Warning "makensis not found on PATH; skipped NSIS .exe installer (install NSIS or run in GitHub Actions)."
    }

    Get-ChildItem $DistDir -Filter "Webizen-Browser-$Version-windows-x64*" | ForEach-Object {
        $hash = (Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLower()
        "$hash  $($_.Name)"
    } | Set-Content (Join-Path $DistDir "SHA256SUMS-windows-x64.txt")
} finally {
    Pop-Location
}
