param([switch]$SkipChecks, [switch]$PublicOnly, [switch]$VersionedDev, [switch]$VerifyOnly, [switch]$DevOnly)
if ($DevOnly -and ($PublicOnly -or $VerifyOnly)) { throw "Use DevOnly separately from public and verification-only builds." }
if ($DevOnly) { $VersionedDev = $true }
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
function Preserve-LockedExecutable([string]$RelativePath) {
    $releaseRoot = [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot 'target/release'))
    $targetPath = [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot $RelativePath))
    if ((Split-Path -Parent $targetPath) -ne $releaseRoot) { throw 'Executable path escaped release directory.' }
    if (-not (Test-Path -LiteralPath $targetPath)) { return }
    try {
        $stream = [System.IO.File]::Open($targetPath, 'Open', 'ReadWrite', 'None')
        $stream.Dispose()
    } catch [System.IO.IOException] {
        $preservedPath = Join-Path $releaseRoot (([System.IO.Path]::GetFileNameWithoutExtension($targetPath)) + '-running-' + [guid]::NewGuid().ToString('N') + '.exe')
        if ((Split-Path -Parent $preservedPath) -ne $releaseRoot) { throw 'Preserved path escaped release directory.' }
        Move-Item -LiteralPath $targetPath -Destination $preservedPath
        Write-Output ('Preserved running build at ' + $preservedPath)
    }
}
function Remove-ObsoleteBuilds {
    $releaseRoot = [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot 'target/release'))
    $obsoleteNames = @(
        'uptime-save-mod-manager.exe', 'uptime-save-mod-manager.d',
        'uptime-save-mod-manager-gpui.exe', 'uptime-save-mod-manager-gpui.d',
        'uptime_save_mod_manager.pdb', 'uptime_save_mod_manager_gpui.pdb',
        'noryx-savegame-toolbox.d', 'noryx_savegame_toolbox.pdb'
    )
    $files = @(Get-ChildItem -LiteralPath $releaseRoot -File)
    if ($files.Count -gt 128) { throw 'Unexpected release directory contents; cleanup stopped.' }
    foreach ($file in $files) {
        $isRunningCopy = $file.Name -match '^noryx-(uptime-tools|savegame-toolbox)-running-[a-zA-Z0-9.-]+\.exe$'
        if ($file.Name -notin $obsoleteNames -and -not $isRunningCopy) { continue }
        $candidate = [System.IO.Path]::GetFullPath($file.FullName)
        if ((Split-Path -Parent $candidate) -ne $releaseRoot -or ($file.Attributes -band [System.IO.FileAttributes]::ReparsePoint)) {
            throw 'Unsafe obsolete artifact path; cleanup stopped.'
        }
        try {
            $stream = [System.IO.File]::Open($candidate, 'Open', 'ReadWrite', 'None')
            $stream.Dispose()
            Remove-Item -LiteralPath $candidate -ErrorAction Stop
            Write-Output ('Removed obsolete app build: ' + $file.Name)
        } catch [System.IO.IOException] {
            Write-Output ('Kept running/locked app build until it is closed: ' + $file.Name)
        } catch [System.UnauthorizedAccessException] {
            Write-Output ('Kept app build that could not be removed: ' + $file.Name)
        }
    }
}
Push-Location $PSScriptRoot
$previousNotices = [Environment]::GetEnvironmentVariable('NORYX_NOTICES_FILE', 'Process')
try {
    $metadataText = & cargo metadata --format-version 1 --locked --filter-platform x86_64-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) { throw 'Dependency metadata failed.' }
    $metadata = $metadataText | ConvertFrom-Json
    $package = $metadata.packages | Where-Object name -EQ 'noryx-uptime-tools'
    $notices = [System.Text.StringBuilder]::new()
    [void]$notices.AppendLine('NORYX | Uptime Tools — license and third-party notices')
    [void]$notices.AppendLine((Get-Content -LiteralPath 'LICENSE' -Raw))
    [void]$notices.AppendLine('Text input adapted from GPUI examples: Apache-2.0, Zed Industries and contributors.')
    [void]$notices.AppendLine('Third-party components used by NORYX | Uptime Tools')
    if ($metadata.packages.Count -gt 1024) { throw 'Dependency count exceeds build bound.' }
    foreach ($dependency in ($metadata.packages | Sort-Object name, version)) {
        if ($dependency.name -eq $package.name) { continue }
        [void]$notices.AppendLine("`n============================================================")
        [void]$notices.AppendLine($dependency.name + ' ' + $dependency.version + ' | ' + $dependency.license)
        $folder = Split-Path -Parent $dependency.manifest_path
        $licenseFiles = @(Get-ChildItem -LiteralPath $folder -File | Where-Object Name -Match '^(LICENSE|COPYING|NOTICE)' | Select-Object -First 16)
        foreach ($licenseFile in $licenseFiles) {
            if ($licenseFile.Length -gt 4MB) { throw 'Oversized dependency notice.' }
            [void]$notices.AppendLine("`n" + $licenseFile.Name + "`n")
            [void]$notices.AppendLine((Get-Content -LiteralPath $licenseFile.FullName -Raw))
        }
        if ($notices.Length -gt 16MB) { throw 'Notice bundle exceeds limit.' }
    }
    foreach ($assetLicense in @('assets/fonts/OFL.txt', 'assets/MAP_ICONS_LICENSE.txt', 'assets/icons/LICENSE.md', 'NOTICE-LUCIDE')) {
        [void]$notices.AppendLine("`n=== $assetLicense ===")
        [void]$notices.AppendLine((Get-Content -LiteralPath (Join-Path 'crates/noryx-ui' $assetLicense) -Raw))
    }
    if ($notices.Length -gt 16MB) { throw 'Notice bundle exceeds limit.' }
    New-Item -ItemType Directory -Force 'target' | Out-Null
    $noticePath = Join-Path $PSScriptRoot 'target/THIRD_PARTY_NOTICES.txt'
    $noticeText = $notices.ToString() + [Environment]::NewLine
    if (-not (Test-Path -LiteralPath $noticePath) -or [System.IO.File]::ReadAllText($noticePath) -ne $noticeText) {
        [System.IO.File]::WriteAllText($noticePath, $noticeText, [System.Text.UTF8Encoding]::new($false))
    }
    [Environment]::SetEnvironmentVariable('NORYX_NOTICES_FILE', $noticePath, 'Process')
    if (-not $SkipChecks) {
        & cargo fmt --all --check
        if ($LASTEXITCODE -ne 0) { throw 'Formatting failed.' }
        $checkScope = if ($PublicOnly) { @('-p', 'noryx-uptime-tools', '--no-default-features') } else { @('--workspace', '--all-features') }
        & cargo clippy @checkScope --all-targets --locked -- -D warnings
        if ($LASTEXITCODE -ne 0) { throw 'Clippy failed.' }
        & cargo test @checkScope --locked
        if ($LASTEXITCODE -ne 0) { throw 'Tests failed.' }
    }
    if (-not $DevOnly) {
        Preserve-LockedExecutable 'target/release/noryx-uptime-tools.exe'
        & cargo build -p noryx-uptime-tools --release --no-default-features --locked --timings
        if ($LASTEXITCODE -ne 0) { throw 'Release build failed.' }
    }
    if (-not $PublicOnly) {
        Preserve-LockedExecutable 'target/release/noryx-component-lab.exe'
        & cargo build -p noryx-component-lab --release --locked
        if ($LASTEXITCODE -ne 0) { throw 'Component Lab release build failed.' }
    }
    if (-not $DevOnly) {
        $assetOutput = Join-Path $PSScriptRoot 'target/asset-verification.json'
        $assetError = Join-Path $PSScriptRoot 'target/asset-verification.stderr.txt'
        $assetProcess = Start-Process -FilePath (Join-Path $PSScriptRoot 'target/release/noryx-uptime-tools.exe') -ArgumentList '--verify-assets' -WindowStyle Hidden -RedirectStandardOutput $assetOutput -RedirectStandardError $assetError -PassThru
        if (-not $assetProcess.WaitForExit(30000)) { $assetProcess.Kill(); throw 'Asset verification timed out.' }
        if ($assetProcess.ExitCode -ne 0) { throw ('Asset verification failed: ' + (Get-Content -LiteralPath $assetError -Raw)) }
        $assets = Get-Content -LiteralPath $assetOutput -Raw | ConvertFrom-Json
        if (-not $assets.exe_icon_resource -or $assets.icon_frames -ne 7 -or $assets.version -ne $package.version -or (-not $assets.embedded_attributions -or $assets.license_texts -ne 'release-asset' -or $assets.license_url -ne "https://github.com/mKpwnz/noryx-uptime-tools/releases/download/v$($package.version)/noryx-uptime-tools-v$($package.version)-licenses.txt") -or $assets.preview_tools -or $assets.dev_build) {
            throw 'Public standalone asset/version/notice report does not match the release.'
        }
        $versionInfo = [System.Diagnostics.FileVersionInfo]::GetVersionInfo((Join-Path $PSScriptRoot 'target/release/noryx-uptime-tools.exe'))
        if ($versionInfo.CompanyName -ne 'NORYX' -or $versionInfo.ProductName -ne 'NORYX | Uptime Tools' -or $versionInfo.ProductVersion -ne $package.version) {
            throw 'Windows product/version metadata does not match the release.'
        }
        if (-not $VerifyOnly) {
            $deliveryName = 'noryx-uptime-tools-' + $package.version + '-windows-x64'
            $destination = Join-Path $PSScriptRoot ('dist/' + $deliveryName)
            if ($VersionedDev -and (Test-Path -LiteralPath $destination)) { throw "Delivery already exists for $($package.version)" }
            New-Item -ItemType Directory -Force $destination | Out-Null
            Copy-Item -LiteralPath 'target/release/noryx-uptime-tools.exe' -Destination (Join-Path $destination 'noryx-uptime-tools.exe') -Force
            $deliveryFiles = @(Get-ChildItem -LiteralPath $destination -Force)
            if ($deliveryFiles.Count -ne 1 -or $deliveryFiles[0].Name -ne 'noryx-uptime-tools.exe' -or $deliveryFiles[0].PSIsContainer -or ($deliveryFiles[0].Attributes -band [System.IO.FileAttributes]::ReparsePoint)) {
                throw 'Public delivery must contain only noryx-uptime-tools.exe. Keep Component Lab and library files in developer output.'
            }
            $binaryHash = (Get-FileHash -LiteralPath (Join-Path $destination 'noryx-uptime-tools.exe') -Algorithm SHA256).Hash.ToLowerInvariant()
            @{version=$package.version; sha256=$binaryHash; asset='noryx-uptime-tools.exe'; standalone=$true; license_texts='release-asset'} | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $PSScriptRoot 'target/release-delivery.json') -Encoding utf8
        }
    }
    if (-not $PublicOnly) {
        Preserve-LockedExecutable 'target/release/noryx-uptime-tools.exe'
        & cargo build -p noryx-uptime-tools --release --features diagnostics --locked
        if ($LASTEXITCODE -ne 0) { throw 'Local diagnostics build failed.' }
        $devOutput = Join-Path $PSScriptRoot 'target/asset-verification.development.json'
        $devError = Join-Path $PSScriptRoot 'target/asset-verification.development.stderr'
        $devProcess = Start-Process -FilePath (Join-Path $PSScriptRoot 'target/release/noryx-uptime-tools.exe') -ArgumentList '--verify-assets' -WindowStyle Hidden -RedirectStandardOutput $devOutput -RedirectStandardError $devError -PassThru
        if (-not $devProcess.WaitForExit(30000)) { $devProcess.Kill(); throw 'Development asset verification timed out.' }
        if ($devProcess.ExitCode -ne 0) { throw 'Development asset verification failed.' }
        $devAssets = Get-Content -LiteralPath $devOutput -Raw | ConvertFrom-Json
        if ($DevOnly) {
            $info = [System.Diagnostics.FileVersionInfo]::GetVersionInfo((Join-Path $PSScriptRoot 'target/release/noryx-uptime-tools.exe'))
            if ($info.ProductVersion -ne $package.version -or $info.CompanyName -ne 'NORYX' -or -not $devAssets.exe_icon_resource -or $devAssets.icon_frames -ne 7 -or -not $devAssets.embedded_attributions) { throw 'Development metadata or assets mismatch.' }
        }
        if (-not $devAssets.preview_tools -or -not $devAssets.dev_build -or $devAssets.version -ne $package.version) { throw 'Diagnostics must be enabled only in the local development output.' }
    }
    if (-not $VersionedDev -and -not $VerifyOnly) { Remove-ObsoleteBuilds }
    if (-not $PublicOnly) {
        $testDirectory = Join-Path $PSScriptRoot 'target/update-test'
        New-Item -ItemType Directory -Force $testDirectory | Out-Null
        & rustfmt --edition 2024 --check tools/update-test.rs
        if ($LASTEXITCODE -ne 0) { throw 'Updater test launcher formatting failed.' }
        & rustc --edition 2024 -D warnings -O tools/update-test.rs -o (Join-Path $testDirectory 'noryx-uptime-tools-update-test.exe')
        if ($LASTEXITCODE -ne 0) { throw 'Updater test launcher build failed.' }
        . (Join-Path $PSScriptRoot 'build-support/dev-output.ps1')
        if (-not $VerifyOnly) { Export-DevBuild $package.version $PSScriptRoot -VersionedDev $VersionedDev }
    }
    if ($PublicOnly -and -not $VerifyOnly) {
        . (Join-Path $PSScriptRoot 'build-support/dev-output.ps1')
        Export-DevBuild $package.version $PSScriptRoot $false $true -VersionedDev $VersionedDev
    }
    Write-Output ('Cargo build executable: ' + (Join-Path $PSScriptRoot 'target/release/noryx-uptime-tools.exe'))
    if (-not $VerifyOnly -and -not $DevOnly) { Write-Output ('Built standalone release: ' + (Join-Path $destination 'noryx-uptime-tools.exe')) }
} finally {
    [Environment]::SetEnvironmentVariable('NORYX_NOTICES_FILE', $previousNotices, 'Process')
    Pop-Location
}
