param(
    [string]$Version = "",
    [string]$ExePath = "target\release\gitloom.exe",
    [string]$Artifact = "gitloom-windows-setup",
    [string]$OutputDir = "dist",
    [string]$Iscc = "",
    [ValidateSet("inno", "nsis")]
    [string]$Engine = "inno",
    # Legacy fallback only: used when -Engine nsis is explicitly passed.
    [string]$Makensis = ""
)

$ErrorActionPreference = "Stop"
$repo = Split-Path -Parent $PSScriptRoot
Push-Location $repo
try {
    if (-not $Version) {
        $manifest = Get-Content "Cargo.toml" -Raw
        if ($manifest -notmatch '(?ms)\[workspace\.package\].*?^version\s*=\s*"([^"]+)"') {
            throw "Could not read workspace version from Cargo.toml"
        }
        $Version = $Matches[1]
    }

    $exe = if ([IO.Path]::IsPathRooted($ExePath)) { $ExePath } else { Join-Path $repo $ExePath }
    if (-not (Test-Path -LiteralPath $exe)) {
        throw "GitLoom executable not found: $exe (build it before running this script)"
    }
    $exe = (Resolve-Path -LiteralPath $exe).ProviderPath

    $outDir = if ([IO.Path]::IsPathRooted($OutputDir)) { $OutputDir } else { Join-Path $repo $OutputDir }
    New-Item -ItemType Directory -Force -Path $outDir | Out-Null
    $outDir = (Resolve-Path -LiteralPath $outDir).ProviderPath
    $out = Join-Path $outDir "$Artifact.exe"

    if ($Engine -eq "inno") {
        if (-not $Iscc) {
            $pf86 = [Environment]::GetFolderPath("ProgramFilesX86")
            $candidates = @(
                $(if ($pf86) { Join-Path $pf86 "Inno Setup 6\ISCC.exe" }),
                (Join-Path $env:ProgramFiles "Inno Setup 6\ISCC.exe"),
                $(if ($env:LOCALAPPDATA) { Join-Path $env:LOCALAPPDATA "Programs\Inno Setup 6\ISCC.exe" })
            )
            $Iscc = $candidates | Where-Object { $_ -and (Test-Path -LiteralPath $_) } | Select-Object -First 1
            if (-not $Iscc) {
                $fromPath = Get-Command iscc.exe -ErrorAction SilentlyContinue
                if ($fromPath) { $Iscc = $fromPath.Source }
            }
        }
        if (-not $Iscc -or -not (Test-Path -LiteralPath $Iscc)) {
            throw "ISCC.exe was not found. Install Inno Setup 6 (e.g. winget install JRSoftware.InnoSetup or choco install innosetup -y) or pass -Iscc."
        }

        & $Iscc /Qp `
            "/DMyAppVersion=$Version" `
            "/DMyAppOutDir=$outDir" `
            "/DMyAppOutputBaseFilename=$Artifact" `
            "/DMyAppExe=$exe" `
            "$repo\packaging\windows\installer.iss"
        if ($LASTEXITCODE -ne 0) { throw "ISCC failed with exit code $LASTEXITCODE" }
    } else {
        if (-not $Makensis) {
            $candidates = @(
                (Join-Path ${env:ProgramFiles(x86)} "NSIS\makensis.exe"),
                (Join-Path $env:ProgramFiles "NSIS\makensis.exe")
            )
            $Makensis = $candidates | Where-Object { $_ -and (Test-Path -LiteralPath $_) } | Select-Object -First 1
            if (-not $Makensis) {
                $fromPath = Get-Command makensis.exe -ErrorAction SilentlyContinue
                if ($fromPath) { $Makensis = $fromPath.Source }
            }
        }
        if (-not $Makensis -or -not (Test-Path -LiteralPath $Makensis)) {
            throw "makensis.exe was not found. Install NSIS 3 (e.g. winget install NSIS.NSIS) or pass -Makensis, or omit -Engine nsis to use Inno Setup."
        }

        # NSIS' numeric version fields require four parts. Display versions keep the original value.
        $numeric = ($Version -split "-")[0]
        if (($numeric -split "\.").Count -eq 3) { $numeric = "$numeric.0" }
        if ($numeric -notmatch '^\d+\.\d+\.\d+\.\d+$') {
            throw "Version '$Version' cannot be formatted as an NSIS numeric version"
        }

        & $Makensis /INPUTCHARSET UTF8 "/DVERSION=$Version" "/DVERSION4=$numeric" "/DOUTFILE=$out" `
            "/DEXEFILE=$exe" "/DICONFILE=$repo\app\assets\icon.ico" `
            "$repo\packaging\windows\installer.nsi"
        if ($LASTEXITCODE -ne 0) { throw "makensis failed with exit code $LASTEXITCODE" }
    }

    if (-not (Test-Path -LiteralPath $out)) {
        throw "Installer output was not produced: $out"
    }
    $hash = (Get-FileHash -LiteralPath $out -Algorithm SHA256).Hash.ToLower()
    "$hash  $(Split-Path -Leaf $out)" | Set-Content -Encoding ascii "$out.sha256"
    Write-Host "Windows installer: $out ($hash)"
} finally {
    Pop-Location
}
