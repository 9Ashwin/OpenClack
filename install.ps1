# OpenClack Windows 1-Click Installer / Updater
# Usage:
#   irm https://raw.githubusercontent.com/9Ashwin/OpenClack/main/install.ps1 | iex
#
# Optional environment variables:
#   $env:OPENCLACK_VERSION          Pin a specific release tag (e.g. "v0.2.2"); defaults to latest
#   $env:OPENCLACK_INSTALL_DIR      Custom install directory (default: %LOCALAPPDATA%\Programs\OpenClack)
#   $env:OPENCLACK_NO_LAUNCH = "1"  Install without launching OpenClack afterwards
#   $env:OPENCLACK_DESKTOP_SHORTCUT = "1"  Also create a Desktop shortcut

$ErrorActionPreference = "Stop"

function Write-Info([string]$msg) {
    Write-Host "[OpenClack] $msg" -ForegroundColor Cyan
}

function Write-Ok([string]$msg) {
    Write-Host "[OpenClack] $msg" -ForegroundColor Green
}

function Write-Warn([string]$msg) {
    Write-Host "[OpenClack] $msg" -ForegroundColor Yellow
}

function Install-OpenClack {
    # Ensure TLS 1.2+ on Windows PowerShell 5.1
    try {
        $protocols = [Net.SecurityProtocolType]::Tls12
        if ([Enum]::GetNames([Net.SecurityProtocolType]) -contains "Tls13") {
            $protocols = $protocols -bor [Net.SecurityProtocolType]::Tls13
        }
        [Net.ServicePointManager]::SecurityProtocol = $protocols
    } catch {
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    }

    if (-not [Environment]::Is64BitOperatingSystem) {
        throw "OpenClack requires 64-bit Windows 10 or Windows 11."
    }

    $repo = "9Ashwin/OpenClack"
    $apiUrl = if ($env:OPENCLACK_VERSION) {
        $tag = $env:OPENCLACK_VERSION.Trim()
        if (-not $tag.StartsWith("v")) { $tag = "v$tag" }
        "https://api.github.com/repos/$repo/releases/tags/$tag"
    } else {
        "https://api.github.com/repos/$repo/releases/latest"
    }

    $headers = @{
        "User-Agent" = "OpenClack-Installer"
        "Accept"     = "application/vnd.github+json"
    }

    Write-Info "Checking latest release from GitHub..."
    $tagName = $null
    $assetName = "OpenClack-Windows-x64.exe"
    $downloadUrl = $null
    $expectedSha256 = $null

    try {
        $release = Invoke-RestMethod -Uri $apiUrl -Headers $headers -TimeoutSec 30
        if ($release -and $release.tag_name) {
            $tagName = [string]$release.tag_name
            $asset = $release.assets | Where-Object { $_.name -ieq "OpenClack-Windows-x64.exe" } | Select-Object -First 1
            if (-not $asset) {
                $asset = $release.assets | Where-Object { $_.name -ilike "*.exe" } | Select-Object -First 1
            }
            if ($asset -and $asset.browser_download_url) {
                $assetName = [string]$asset.name
                $downloadUrl = [string]$asset.browser_download_url
                if ($asset.PSObject.Properties.Name -contains "digest" -and $asset.digest) {
                    $digestStr = [string]$asset.digest
                    if ($digestStr -match "^sha256:([0-9a-fA-F]{64})$") {
                        $expectedSha256 = $Matches[1].ToLowerInvariant()
                    }
                }
            }
        }
    } catch {
        Write-Warn "GitHub REST API unavailable ($($_.Exception.Message)); falling back to GitHub Releases web endpoint..."
    }

    if (-not $downloadUrl) {
        if ($env:OPENCLACK_VERSION) {
            $tagName = $env:OPENCLACK_VERSION.Trim()
            if (-not $tagName.StartsWith("v")) { $tagName = "v$tagName" }
        } else {
            $webHeaders = @{
                "User-Agent" = "OpenClack-Installer"
                "Accept"     = "application/json"
            }
            $webRelease = Invoke-RestMethod -Uri "https://github.com/$repo/releases/latest" -Headers $webHeaders -TimeoutSec 30
            if (-not $webRelease -or -not $webRelease.tag_name) {
                throw "Failed to determine latest OpenClack release version."
            }
            $tagName = [string]$webRelease.tag_name
        }
        $downloadUrl = "https://github.com/$repo/releases/download/$tagName/$assetName"
    }

    if (-not ($downloadUrl.StartsWith("https://github.com/$repo/releases/") -or $downloadUrl.StartsWith("https://objects.githubusercontent.com/"))) {
        throw "Refusing untrusted download URL: $downloadUrl"
    }

    $installDir = if ($env:OPENCLACK_INSTALL_DIR) {
        $env:OPENCLACK_INSTALL_DIR
    } else {
        Join-Path $env:LOCALAPPDATA "Programs\OpenClack"
    }
    New-Item -ItemType Directory -Force -Path $installDir | Out-Null

    $targetExe = Join-Path $installDir "OpenClack.exe"
    $tempExe = Join-Path $installDir "OpenClack.exe.download"

    Write-Info "Downloading OpenClack $tagName ($assetName)..."
    $prevProgress = $ProgressPreference
    $ProgressPreference = "SilentlyContinue"
    try {
        Invoke-WebRequest -Uri $downloadUrl -OutFile $tempExe -Headers $headers -UseBasicParsing -TimeoutSec 120
    } finally {
        $ProgressPreference = $prevProgress
    }

    $fileInfo = Get-Item -LiteralPath $tempExe
    if ($fileInfo.Length -lt 524288) {
        Remove-Item -LiteralPath $tempExe -Force -ErrorAction SilentlyContinue
        throw "Downloaded binary is unexpectedly small ($($fileInfo.Length) bytes). Aborting."
    }

    # Verify Windows PE ("MZ") magic header
    $fs = [System.IO.File]::OpenRead($tempExe)
    try {
        $b0 = $fs.ReadByte()
        $b1 = $fs.ReadByte()
    } finally {
        $fs.Dispose()
    }
    if ($b0 -ne 0x4D -or $b1 -ne 0x5A) {
        Remove-Item -LiteralPath $tempExe -Force -ErrorAction SilentlyContinue
        throw "Downloaded file is not a valid Windows executable."
    }

    # Verify SHA-256 against official GitHub Release digest when provided
    $actualSha256 = (Get-FileHash -LiteralPath $tempExe -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($expectedSha256) {
        if ($actualSha256 -ne $expectedSha256) {
            Remove-Item -LiteralPath $tempExe -Force -ErrorAction SilentlyContinue
            throw "SHA-256 mismatch! Expected $expectedSha256, got $actualSha256."
        }
        Write-Ok "SHA-256 verified: $($actualSha256.Substring(0, 16))..."
    }

    # Stop any running OpenClack process cleanly before replacing the binary
    $running = Get-Process -ErrorAction SilentlyContinue | Where-Object {
        $_.ProcessName -ieq "OpenClack" -or $_.ProcessName -ieq "OpenClack-Windows-x64"
    }
    if ($running) {
        Write-Info "Stopping running OpenClack instance..."
        $running | Stop-Process -Force -ErrorAction SilentlyContinue
        Start-Sleep -Milliseconds 600
    }

    # Atomic replace with brief retry in case Defender is scanning the file
    $moved = $false
    for ($i = 0; $i -lt 10; $i++) {
        try {
            Move-Item -LiteralPath $tempExe -Destination $targetExe -Force
            $moved = $true
            break
        } catch {
            Start-Sleep -Milliseconds 300
        }
    }
    if (-not $moved) {
        Remove-Item -LiteralPath $tempExe -Force -ErrorAction SilentlyContinue
        throw "Could not replace $targetExe. Please close OpenClack and retry."
    }

    # Clear Mark-of-the-Web so SmartScreen does not prompt unnecessarily
    try {
        Unblock-File -LiteralPath $targetExe -ErrorAction SilentlyContinue
    } catch {}

    # Create Start Menu shortcut (and optional Desktop shortcut)
    try {
        $shell = New-Object -ComObject WScript.Shell
        $startMenuDir = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs"
        if (Test-Path $startMenuDir) {
            $lnkPath = Join-Path $startMenuDir "OpenClack.lnk"
            $sc = $shell.CreateShortcut($lnkPath)
            $sc.TargetPath = $targetExe
            $sc.WorkingDirectory = $installDir
            $sc.IconLocation = "$targetExe,0"
            $sc.Description = "OpenClack - Native Desktop Companion"
            $sc.Save()
        }
        if ($env:OPENCLACK_DESKTOP_SHORTCUT -eq "1") {
            $desktopDir = [Environment]::GetFolderPath("Desktop")
            if ($desktopDir -and (Test-Path $desktopDir)) {
                $deskLnk = Join-Path $desktopDir "OpenClack.lnk"
                $sc2 = $shell.CreateShortcut($deskLnk)
                $sc2.TargetPath = $targetExe
                $sc2.WorkingDirectory = $installDir
                $sc2.IconLocation = "$targetExe,0"
                $sc2.Description = "OpenClack - Native Desktop Companion"
                $sc2.Save()
            }
        }
    } catch {
        Write-Warn "Shortcut creation skipped: $($_.Exception.Message)"
    }

    Write-Ok "Installed OpenClack $tagName to: $targetExe"

    if ($env:OPENCLACK_NO_LAUNCH -ne "1") {
        Write-Info "Launching OpenClack..."
        Start-Process -FilePath $targetExe -WorkingDirectory $installDir
    }

    Write-Host ""
    Write-Host "Tip: Right-click the desktop cat or system tray icon to open Settings." -ForegroundColor Gray
    Write-Host "     Built-in auto-updater is enabled; future updates install with 1 click." -ForegroundColor Gray
}

Install-OpenClack
