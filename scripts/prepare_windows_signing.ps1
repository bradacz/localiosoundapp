#requires -Version 7.0
# Run in a Windows GitHub Actions step before the Tauri build. The next step
# uses the Azure CLI session established by azure/login with GitHub OIDC.
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if ($env:STUDIO_SIGN_ENDPOINT -cne 'https://plc.codesigning.azure.net') {
    throw 'STUDIO_SIGN_ENDPOINT must be the Poland Central Artifact Signing endpoint.'
}
if ($env:STUDIO_SIGN_ACCOUNT -notmatch '\A(?=.{3,24}\z)(?!one)[a-z][a-z0-9]*(?:-[a-z0-9]+)*\z') {
    throw 'Missing or invalid STUDIO_SIGN_ACCOUNT.'
}
if ($env:STUDIO_SIGN_PROFILE -notmatch '\A(?=.{5,100}\z)[a-z][a-z0-9]*(?:-[a-z0-9]+)*\z') {
    throw 'Missing or invalid STUDIO_SIGN_PROFILE.'
}
if (-not $IsWindows -or -not $env:RUNNER_TEMP -or -not $env:GITHUB_ENV) {
    throw 'This script requires a Windows GitHub Actions runner.'
}

# Dlib 1.0.151 targets net10.0. Use the x64 SDK tool, not the older 20348 SDK.
$runtimes = & dotnet --list-runtimes
if ($LASTEXITCODE -ne 0 -or -not ($runtimes -match '^Microsoft\.NETCore\.App 10\.0\.')) {
    throw 'Install the .NET 10 x64 runtime before setting up Artifact Signing.'
}
$sdkBin = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
$sdk = Get-ChildItem -LiteralPath $sdkBin -Directory |
    Where-Object {
        $_.Name -match '^10\.0\.\d+\.\d+$' -and [version]$_.Name -ge [version]'10.0.22621.0' -and
        (Test-Path -LiteralPath (Join-Path $_.FullName 'x64\signtool.exe') -PathType Leaf)
    } |
    Sort-Object { [version]$_.Name } -Descending |
    Select-Object -First 1
if (-not $sdk) { throw 'No supported Windows SDK x64 SignTool found.' }
$signTool = Join-Path $sdk.FullName 'x64\signtool.exe'

# The package contains native code loaded by SignTool. Check the original
# NuGet archive before extracting any files into the fresh job directory.
$version = '1.0.151'
$sha256 = '35375a4bc4e1102da729fc3d8d9925f774c3baae6b8b7ff6398d948ca9ab0d8a'
$url = "https://api.nuget.org/v3-flatcontainer/microsoft.artifactsigning.client/$version/microsoft.artifactsigning.client.$version.nupkg"
$work = Join-Path $env:RUNNER_TEMP ("studio-signing-" + [guid]::NewGuid())
New-Item -Path $work -ItemType Directory | Out-Null
$package = Join-Path $work 'client.nupkg'
Invoke-WebRequest -Uri $url -OutFile $package -MaximumRetryCount 2 -TimeoutSec 120
if ((Get-FileHash -LiteralPath $package -Algorithm SHA256).Hash -ne $sha256) {
    throw 'Microsoft.ArtifactSigning.Client package checksum mismatch.'
}
[System.IO.Compression.ZipFile]::ExtractToDirectory($package, (Join-Path $work 'client'))
$dlib = Join-Path $work 'client\bin\x64\Azure.CodeSigning.Dlib.dll'
if (-not (Test-Path -LiteralPath $dlib -PathType Leaf)) { throw 'Missing x64 Artifact Signing Dlib.' }

$metadata = Join-Path $work 'metadata.json'
@{
    Endpoint = $env:STUDIO_SIGN_ENDPOINT
    CodeSigningAccountName = $env:STUDIO_SIGN_ACCOUNT
    CertificateProfileName = $env:STUDIO_SIGN_PROFILE
    ExcludeCredentials = @(
        'EnvironmentCredential', 'ManagedIdentityCredential', 'WorkloadIdentityCredential',
        'SharedTokenCacheCredential', 'VisualStudioCredential', 'VisualStudioCodeCredential',
        'AzurePowerShellCredential', 'AzureDeveloperCliCredential', 'InteractiveBrowserCredential'
    )
} | ConvertTo-Json | Set-Content -LiteralPath $metadata -Encoding utf8NoBOM
@(
    "STUDIO_SIGNTOOL=$signTool"
    "STUDIO_SIGN_DLIB=$dlib"
    "STUDIO_SIGN_METADATA=$metadata"
) | Add-Content -LiteralPath $env:GITHUB_ENV -Encoding utf8NoBOM
