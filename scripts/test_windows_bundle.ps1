#requires -Version 7.0
# Disposable Windows runner only. This job has no Azure identity or release keys.
param([string] $FilePath)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
if (-not $IsWindows -or $env:GITHUB_ACTIONS -ne 'true' -or $env:ACTIONS_ID_TOKEN_REQUEST_URL) {
    throw 'Use an unprivileged Windows Actions job for this test.'
}

if ($FilePath) {
    # Tauri and makensis call this script from different working directories.
    # Only an actual rejection by SignTool counts. Invalid paths or headers fail the test.
    $item = Get-Item -LiteralPath $FilePath
    try {
        & "$PSScriptRoot/sign_windows.ps1" -FilePath $item.FullName -VerifyOnly
        throw "Unexpected signature on unsigned fixture $item"
    } catch {
        if ($_.Exception.Message -notlike 'SignTool verification failed*') { throw }
    }
    Add-Content -LiteralPath $env:STUDIO_TEST_HOOKS -Value $item.Name
    exit 0
}

$target = 'x86_64-pc-windows-msvc'
$dir = "src-tauri/target/$target/release"
$app = 'localiosound-desktop.exe'
New-Item -ItemType Directory -Path $dir | Out-Null
$source = Join-Path $env:RUNNER_TEMP 'fixture.rs'
Set-Content -LiteralPath $source -Value 'fn main() {}'
rustc --target $target $source -o "$dir/$app"
if ($LASTEXITCODE) { throw 'Fixture compilation failed.' }

foreach ($kind in 'msi','nsis') {
    $env:PACKAGE_TYPE = $kind
    $env:STUDIO_TEST_HOOKS = Join-Path $env:RUNNER_TEMP "hooks-$kind.txt"
    python scripts/configure_release.py
    if ($LASTEXITCODE) { throw "Config failed for $kind" }
    $config = Get-Content src-tauri/tauri.updater.generated.conf.json -Raw | ConvertFrom-Json
    $hook = $config.bundle.windows.signCommand
    if ($hook.cmd -ne 'pwsh.exe' -or $hook.args[-3] -ne "$PSScriptRoot/sign_windows.ps1".Replace('\','/') -or
        $hook.args[-2] -ne '-FilePath' -or $hook.args[-1] -ne '%1') {
        throw "Invalid Tauri hook for $kind"
    }
    # Keep the release config intact. Only the test copy uses the verification callback.
    $hook.args[-3] = $PSCommandPath.Replace('\','/')
    $config.bundle.createUpdaterArtifacts = $false
    $testConfig = Join-Path $env:RUNNER_TEMP "tauri.$kind.json"
    $config | ConvertTo-Json -Depth 12 | Set-Content -LiteralPath $testConfig
    npx --yes --package=@tauri-apps/cli@2.10.1 tauri bundle --ci --target $target --bundles $kind --config $testConfig
    if ($LASTEXITCODE) { throw "Failed to bundle the $kind fixture." }

    $calls = @(Get-Content -LiteralPath $env:STUDIO_TEST_HOOKS)
    Write-Host "Unsigned files rejected by the $kind hook: $($calls -join ', ')"
    $pattern = if ($kind -eq 'nsis') { '*-setup.exe' } else { '*.msi' }
    $files = @(Get-ChildItem -LiteralPath "$dir/bundle" -File -Recurse -Filter $pattern)
    if ($files.Count -ne 1 -or $calls -notcontains $app -or $calls -notcontains $files[0].Name) {
        throw "Missing $kind app or installer callback."
    }
    if ($kind -eq 'nsis' -and !($calls -match '^nst[0-9a-f]{1,4}\.(tmp|exe)$')) {
        throw 'Missing NSIS uninstaller callback.'
    }
}
