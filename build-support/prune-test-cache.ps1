# PowerShell 7, Windows. Audit by default. Never run from a build or at application startup.
[CmdletBinding(SupportsShouldProcess)]
param([switch]$Apply)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = [IO.Path]::GetFullPath((Split-Path -Parent $PSScriptRoot))
$debugRoot = Join-Path $root 'target/debug'
$cutoff = [DateTime]::UtcNow.AddDays(-14)

function Assert-PlainDirectory([string]$Path) {
    $item = Get-Item -LiteralPath $Path -Force
    if (-not $item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw "Unexpected directory or link at $Path"
    }
}

function Assert-Idle {
    $active = Get-Process -Name cargo,rustc,clippy-driver,rust-analyzer,link,lld-link -ErrorAction SilentlyContinue
    if ($active) { throw 'Wait for Cargo, compilers and Rust tooling to finish.' }
}

function Get-SupersededTestFiles([version]$WorkspaceVersion) {
    $deps = Join-Path $debugRoot 'deps'
    $fingerprints = Join-Path $debugRoot '.fingerprint'
    Assert-PlainDirectory $deps
    Assert-PlainDirectory $fingerprints
    $tests = Get-ChildItem -LiteralPath $deps -File -Filter 'noryx_*.exe'
    $groups = $tests | Where-Object {
        $_.BaseName -match '^noryx_(uptime_tools|component_lab)-[a-f0-9]{16}$'
    } | Group-Object { $_.BaseName.Split('-')[0] }
    foreach ($group in $groups) {
        # Keep the newest two test builds for each target, even on an idle checkout.
        $stale = $group.Group | Sort-Object LastWriteTimeUtc -Descending | Select-Object -Skip 2
        foreach ($test in $stale) {
            if ($test.LastWriteTimeUtc -ge $cutoff) { continue }
            $metadata = Join-Path $fingerprints $test.BaseName.Replace('_', '-')
            if (-not (Test-Path -LiteralPath $metadata -PathType Container)) { continue }
            Assert-PlainDirectory $metadata
            if (-not (Get-ChildItem -LiteralPath $metadata -Filter 'test-*.json' -File)) { continue }
            $depPath = Join-Path $deps ($test.BaseName + '.d')
            if (-not (Test-Path -LiteralPath $depPath -PathType Leaf)) { continue }
            if ((Get-Item -LiteralPath $depPath -Force).LinkType) { continue }
            $version = Get-Content -LiteralPath $depPath -Tail 16 |
                Where-Object { $_ -match '^# env-dep:CARGO_PKG_VERSION=\d+\.\d+\.\d+$' } |
                Select-Object -First 1
            if (-not $version -or [version]$version.Split('=')[1] -ge $WorkspaceVersion) { continue }
            foreach ($extension in '.pdb','.lib','.exp','.d','.exe') {
                $path = Join-Path $deps ($test.BaseName + $extension)
                if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { continue }
                $file = Get-Item -LiteralPath $path -Force
                if ($file.PSIsContainer -or $file.LastWriteTimeUtc -ge $cutoff -or $file.LinkType) { continue }
                if ($file.Attributes -band [IO.FileAttributes]::ReparsePoint) { continue }
                $file
            }
        }
    }
}

if (-not $IsWindows) { throw 'Run this helper in PowerShell 7 on Windows.' }
Assert-PlainDirectory $root
Assert-PlainDirectory (Join-Path $root 'target')
Assert-PlainDirectory $debugRoot
Assert-Idle
$locks = [Collections.Generic.List[IDisposable]]::new()
try {
    foreach ($name in '.cargo-lock','.cargo-artifact-lock','.cargo-build-lock') {
        $path = Join-Path $debugRoot $name
        if ((Get-Item -LiteralPath $path -Force).LinkType) { throw 'Linked lock file.' }
        $locks.Add([IO.File]::Open($path, 'Open', 'Read', 'None'))
    }
    $manifest = Get-Content -LiteralPath (Join-Path $root 'Cargo.toml') -Raw
    if ($manifest -notmatch '(?m)^\[workspace\.package\]\s+version = "(\d+\.\d+\.\d+)"') {
        throw 'Unknown workspace version.'
    }
    $files = @(Get-SupersededTestFiles ([version]$Matches[1]))
    $bytes = 0L
    foreach ($file in $files) { $bytes += $file.Length }
    Write-Output ('Eligible test files {0} ({1:N2} GiB)' -f $files.Count, ($bytes / 1GB))
    if (-not $Apply -or -not $files.Count) { return }
    if (-not $PSCmdlet.ShouldProcess($debugRoot, 'Remove superseded Cargo test artifacts')) { return }
    Assert-Idle
    $removed = 0L
    foreach ($file in $files) {
        $current = Get-Item -LiteralPath $file.FullName -Force
        if ($current.PSIsContainer -or $current.LinkType -or ($current.Attributes -band [IO.FileAttributes]::ReparsePoint)) { continue }
        if ($current.Length -ne $file.Length -or $current.LastWriteTimeUtc -ne $file.LastWriteTimeUtc) { continue }
        try {
            [IO.File]::Open($current.FullName, 'Open', 'Read', 'None').Dispose()
            Remove-Item -LiteralPath $current.FullName -ErrorAction Stop
            $removed += $file.Length
        } catch [IO.IOException] {
            Write-Warning "Kept busy file $($file.Name)"
        }
    }
    Write-Output ('Removed {0:N2} GiB of test files' -f ($removed / 1GB))
} finally {
    foreach ($lock in $locks) { $lock.Dispose() }
}
