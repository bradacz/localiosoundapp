#requires -Version 7.0
# Tauri signCommand supplies %1 as a single argument. Verify again after bundling with -VerifyOnly.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][ValidateNotNullOrEmpty()][string] $FilePath,
    [switch] $VerifyOnly
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
if (-not $IsWindows) { throw 'Windows is required for Authenticode verification.' }

function Get-StudioSigningFile([string] $Variable) {
    $path = [Environment]::GetEnvironmentVariable($Variable)
    if ([string]::IsNullOrWhiteSpace($path) -or
        -not [IO.Path]::IsPathFullyQualified($path) -or
        -not [IO.File]::Exists($path)) {
        throw "$Variable must point to an existing file by absolute path."
    }
    return $path
}

$target = Get-Item -LiteralPath $FilePath
if ($target -isnot [IO.FileInfo] -or $target.Length -eq 0 -or
    ($target.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
    throw 'Signing requires a nonempty regular file.'
}

# NSIS passes the temporary uninstall executable to !uninstfinalize before embedding it.
$isUninstaller = $target.Name -match '^nst[0-9a-f]{1,4}\.(tmp|exe)$' -and
    $target.DirectoryName -eq (Get-Item -LiteralPath ([IO.Path]::GetTempPath())).FullName.TrimEnd('\', '/')
if ($target.Extension -notin '.exe', '.dll', '.msi' -and -not $isUninstaller) {
    throw "Unsupported signing target: $($target.Name)"
}
$file = $target.FullName
$header = [BitConverter]::ToString([byte[]](Get-Content -LiteralPath $file -AsByteStream -TotalCount 8))
$expectedHeader = if ($target.Extension -eq '.msi') { 'D0-CF-11-E0-A1-B1-1A-E1' } else { '4D-5A-*' }
if ($header -notlike $expectedHeader) { throw "Unexpected file format: $file" }

$tool = Get-StudioSigningFile 'STUDIO_SIGNTOOL'
$publisher = $env:STUDIO_SIGN_PUBLISHER
if ([string]::IsNullOrWhiteSpace($publisher)) { throw 'STUDIO_SIGN_PUBLISHER is required.' }

if (-not $VerifyOnly) {
    $dlib = Get-StudioSigningFile 'STUDIO_SIGN_DLIB'
    $metadata = Get-StudioSigningFile 'STUDIO_SIGN_METADATA'
    $profile = Get-Content -LiteralPath $metadata -Raw | ConvertFrom-Json
    if ($profile.Endpoint -notmatch '^https://[a-z0-9]+\.codesigning\.azure\.net/?$' -or
        [string]::IsNullOrWhiteSpace($profile.CodeSigningAccountName) -or
        [string]::IsNullOrWhiteSpace($profile.CertificateProfileName)) {
        throw 'Invalid Azure Artifact Signing metadata.'
    }
    & $tool sign /fd SHA256 /tr 'http://timestamp.acs.microsoft.com' /td SHA256 /dlib $dlib /dmdf $metadata $file
    if ($LASTEXITCODE -ne 0) { throw "SignTool signing failed or returned a warning for $file" }
}

& $tool verify /pa /all /tw /v $file
if ($LASTEXITCODE -ne 0) { throw "SignTool verification failed or returned a warning for $file" }
$signature = Get-AuthenticodeSignature -LiteralPath $file
if ($signature.Status -ne 'Valid' -or $signature.SignatureType -ne 'Authenticode' -or
    -not $signature.SignerCertificate -or -not $signature.TimeStamperCertificate) {
    throw "Missing or invalid embedded Authenticode signature or timestamp for $file"
}
$name = $signature.SignerCertificate.GetNameInfo(
    [System.Security.Cryptography.X509Certificates.X509NameType]::SimpleName, $false
)
if (-not [string]::Equals($name, $publisher, [StringComparison]::Ordinal)) {
    throw "Unexpected publisher for $file"
}
# NSIS can ignore a failed !uninstfinalize command. CI checks the receipt before upload.
if (-not $VerifyOnly -and $env:STUDIO_SIGN_RECEIPT) {
    if (-not [IO.Path]::IsPathFullyQualified($env:STUDIO_SIGN_RECEIPT)) {
        throw 'STUDIO_SIGN_RECEIPT must be an absolute path.'
    }
    $entry = if ($isUninstaller) { 'nsis-uninstaller' } else { $target.Name }
    [IO.File]::AppendAllText($env:STUDIO_SIGN_RECEIPT, $entry + [Environment]::NewLine)
}
Write-Host "Verified timestamped Authenticode signature by $name on $($target.Name)"
