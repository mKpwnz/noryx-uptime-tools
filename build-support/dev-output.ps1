# Shared Git-directory location keeps the same dev entry across linked worktrees.
function Export-DevBuild([string]$Version, [string]$SourceRoot, [bool]$Diagnostics = $true, [bool]$ToolsOnly = $false, [bool]$DevBuild = $Diagnostics, [bool]$VersionedDev = $false) {
    $common = & git rev-parse --path-format=absolute --git-common-dir
    if ($LASTEXITCODE -ne 0) { throw 'Cannot locate development output.' }
    $devRoot = Join-Path (Split-Path -Parent $common.Trim()) 'dev'
    if ($VersionedDev) {
        $devRoot = Join-Path $devRoot ("v" + $Version)
        if (Test-Path -LiteralPath $devRoot) { throw "Development build already exists for $Version" }
    }
    $exports = @(, @('target/release/noryx-uptime-tools.exe', 'noryx-uptime-tools.exe'))
    if (-not $ToolsOnly) {
        $exports += , @('target/release/noryx-component-lab.exe', 'component-lab/noryx-component-lab.exe')
    }
    foreach ($entry in $exports) {
        $source = Join-Path $SourceRoot $entry[0]
        $destination = [IO.Path]::GetFullPath((Join-Path $devRoot $entry[1]))
        if (-not $destination.StartsWith(([IO.Path]::GetFullPath($devRoot) + [IO.Path]::DirectorySeparatorChar), [StringComparison]::OrdinalIgnoreCase)) { throw 'Development export escaped its root.' }
        New-Item -ItemType Directory -Force (Split-Path -Parent $destination) | Out-Null
        if (Test-Path -LiteralPath $destination) {
            if ((Get-FileHash -LiteralPath $source).Hash -eq (Get-FileHash -LiteralPath $destination).Hash) { continue }
            try {
                $stream = [IO.File]::Open($destination, 'Open', 'ReadWrite', 'None')
                $stream.Dispose()
            } catch [IO.IOException] {
                $running = Join-Path $devRoot '.running'
                New-Item -ItemType Directory -Force $running | Out-Null
                Move-Item -LiteralPath $destination -Destination (Join-Path $running (([guid]::NewGuid().ToString('N')) + '.exe'))
            }
        }
        Copy-Item -LiteralPath $source -Destination $destination -Force
    }
    $exe = Join-Path $devRoot 'noryx-uptime-tools.exe'
    @{diagnostics=$Diagnostics; dev_build=$DevBuild; version=$Version; sha256=(Get-FileHash -LiteralPath $exe).Hash.ToLowerInvariant(); built_utc=[DateTime]::UtcNow.ToString('o'); source_commit=(& git rev-parse HEAD); working_tree_changes=(@(& git status --porcelain).Count -gt 0)} | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $devRoot 'windows-build.json') -Encoding utf8
    @'
# Current development builds

Windows: noryx-uptime-tools.exe
Linux: linux/noryx-uptime-tools-linux-x64.AppImage
Component Lab (development only): component-lab/

The full build scripts refresh these fixed paths after successful verification.
windows-build.json and linux-build.json identify the current platform builds.
windows-build.json records Diagnostics and the DEV BUILD identity. Public-only candidates have neither Diagnostics nor the DEV BUILD badge.
These are development builds; public downloads are on GitHub Releases.
'@ | Set-Content -LiteralPath (Join-Path $devRoot 'README.md') -Encoding utf8
    Write-Output ('Current development executable: ' + $exe)
}
