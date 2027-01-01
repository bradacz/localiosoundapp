#requires -Version 7.0
# Fixed 1.2.1 inputs only. Never install, run or upload the test packages.
param([Parameter(Mandatory)][ValidateSet('Prepare', 'Sign')][string] $Phase)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
if (-not $IsWindows -or $env:GITHUB_REPOSITORY -cne 'bradacz/localiosoundapp' -or
    $env:GITHUB_REF -cne 'refs/heads/main' -or $env:GITHUB_EVENT_NAME -cne 'workflow_dispatch') {
    throw 'Run this diagnostic manually on main in the Studio repository.'
}

$kind = $env:PACKAGE_TYPE
switch ($kind) {
    'msi' {
        $filename = 'LocalioSound-Studio_1.2.1_x64_en-US.msi'
        $outerHash = '2f16068d00fa80befa0048203b5c74cdb4baf355e693556c7542b68a4817e3ac'
        $appHash = 'b0b019246cfe29a3f82bb6a7afa6791ed27dc29c76317eb92fc0903601b56701'
        $pattern = '*.msi'
    }
    'nsis' {
        $filename = 'LocalioSound-Studio_1.2.1_x64-setup.exe'
        $outerHash = '38a77627dde266acc4c94f51bf25748a1124425508a9a7ab45a29f81a7711d95'
        $appHash = '7e940d6b43554142168377c537a041229abef8205a9e78788bf2d278cf9933d5'
        $pattern = '*-setup.exe'
    }
    default { throw 'Unsupported package type.' }
}

$work = Join-Path $env:RUNNER_TEMP 'studio-qualification'
$sevenZip = Join-Path $env:ProgramFiles '7-Zip\7z.exe'
$target = 'x86_64-pc-windows-msvc'
$dir = "src-tauri/target/$target/release"
$app = 'localiosound-desktop.exe'
$configPath = 'src-tauri/tauri.updater.generated.conf.json'

function Assert-StudioHash([string] $File, [string] $Expected) {
    if ((Get-FileHash -LiteralPath $File -Algorithm SHA256).Hash -ne $Expected) {
        throw "Unexpected SHA256 for $File"
    }
    Write-Host "Verified SHA256 $Expected for $File"
}

function Expand-StudioApp([string] $Installer, [string] $Destination) {
    New-Item -ItemType Directory -Path $Destination | Out-Null
    if ($kind -eq 'msi') {
        # WiX stores the executable under its File identifier in the embedded cabinet.
        & $sevenZip e -tCompound -y "-o$Destination" $Installer 'app.cab'
        if ($LASTEXITCODE) { throw 'Cannot extract the MSI cabinet.' }
        & $sevenZip e -tCab -y "-o$Destination" "$Destination/app.cab" 'Path'
        if ($LASTEXITCODE) { throw 'Cannot extract the MSI application.' }
        Rename-Item -LiteralPath "$Destination/Path" -NewName $app
    } else {
        & $sevenZip e -tNsis -y "-o$Destination" $Installer $app
        if ($LASTEXITCODE) { throw 'Cannot extract the NSIS application.' }
    }
    if (!(Test-Path -LiteralPath "$Destination/$app" -PathType Leaf)) { throw 'Missing packaged app.' }
}

if ($Phase -eq 'Prepare') {
    python scripts/check_versions.py --tag v1.2.1
    if ($LASTEXITCODE) { throw 'This diagnostic only supports Studio 1.2.1.' }
    New-Item -ItemType Directory -Path $work | Out-Null
    $source = Join-Path $work $filename
    Invoke-WebRequest -Uri "https://releases.localiosound.com/releases/v1.2.1/$filename" -OutFile $source -TimeoutSec 120 -MaximumRetryCount 2
    Assert-StudioHash $source $outerHash
    Expand-StudioApp $source "$work/input"
    Assert-StudioHash "$work/input/$app" $appHash
    New-Item -ItemType Directory -Path $dir | Out-Null
    Copy-Item -LiteralPath "$work/input/$app" -Destination "$dir/$app"

    python scripts/configure_release.py
    if ($LASTEXITCODE) { throw 'Release configuration failed.' }
    $config = Get-Content -LiteralPath $configPath -Raw | ConvertFrom-Json
    $config.bundle.createUpdaterArtifacts = $false
    $config | ConvertTo-Json -Depth 12 | Set-Content -LiteralPath $configPath
    New-Item -ItemType Directory -Path "$work/cli" | Out-Null
    npm install --prefix "$work/cli" --ignore-scripts --no-package-lock --no-audit --no-fund '@tauri-apps/cli@2.10.1'
    if ($LASTEXITCODE) { throw 'Cannot prepare Tauri CLI.' }
    ./scripts/prepare_windows_signing.ps1
    return
}

$identity = az account show --query '{name:user.name,tenant:tenantId,type:user.type}' -o json | ConvertFrom-Json
if ($LASTEXITCODE -or !$env:EXPECTED_CLIENT -or !$env:EXPECTED_TENANT -or
    $identity.name -ne $env:EXPECTED_CLIENT -or $identity.tenant -ne $env:EXPECTED_TENANT -or
    $identity.type -ne 'servicePrincipal') {
    throw 'Unexpected Azure identity.'
}
Write-Host 'Verified the federated client and tenant.'
Assert-StudioHash "$dir/$app" $appHash
$env:STUDIO_SIGN_RECEIPT = Join-Path $work 'signed-files.txt'
if (Test-Path -LiteralPath $env:STUDIO_SIGN_RECEIPT) { throw 'Unexpected signing receipt.' }
& "$work/cli/node_modules/.bin/tauri.cmd" bundle --ci --target $target --bundles $kind --config $configPath
if ($LASTEXITCODE) { throw "Failed to sign and bundle $kind." }
$installers = @(Get-ChildItem -LiteralPath "$dir/bundle" -File -Recurse -Filter $pattern)
if ($installers.Count -ne 1) { throw 'Expected exactly one signed installer.' }
$installer = $installers[0]
$signed = Get-Content -LiteralPath $env:STUDIO_SIGN_RECEIPT
if ($signed -notcontains $app -or $signed -notcontains $installer.Name) {
    throw 'Missing application or installer signature.'
}
./scripts/sign_windows.ps1 -FilePath $installer.FullName -VerifyOnly
# Tauri restores its unsigned input after bundling. Verify the app from the actual output.
Expand-StudioApp $installer.FullName "$work/output"
./scripts/sign_windows.ps1 -FilePath "$work/output/$app" -VerifyOnly
if ($kind -eq 'nsis') {
    # makensis can ignore a failed !uninstfinalize. The production hook records a receipt
    # only after checking the publisher, Authenticode signature and timestamp.
    if ($signed -notcontains 'nsis-uninstaller') { throw 'Missing NSIS uninstaller signature.' }
    Write-Host 'Verified the NSIS uninstaller signing receipt.'
    & $sevenZip e -tNsis -y "-o$work/output" $installer.FullName 'uninstall.exe'
    if ($LASTEXITCODE -or !(Test-Path -LiteralPath "$work/output/uninstall.exe" -PathType Leaf)) {
        throw 'Cannot reconstruct the packaged NSIS uninstaller.'
    }
    ./scripts/sign_windows.ps1 -FilePath "$work/output/uninstall.exe" -VerifyOnly
}
Write-Host "Signed $kind installer SHA256: $((Get-FileHash -LiteralPath $installer.FullName -Algorithm SHA256).Hash)"
Write-Host "Verified Studio 1.2.1 $kind. No artifacts published."
