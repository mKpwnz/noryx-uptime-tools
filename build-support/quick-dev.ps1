# Local edit/build loop. Never package debug binaries or replace verified deliveries.
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    if ($env:CARGO_TARGET_DIR -or $env:CARGO_BUILD_TARGET) {
        throw 'Quick builds require the default local target directory and host platform.'
    }
    $metadata = & cargo metadata --format-version 1 --no-deps --locked | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0 -or $metadata.target_directory -ne (Join-Path $PWD 'target')) {
        throw 'Unexpected Cargo target directory.'
    }
    $tools = $metadata.packages | Where-Object name -EQ 'noryx-uptime-tools'
    # Match the feature graph of the full workspace tests to reuse GPUI and the renderer.
    & cargo build --workspace --all-features --all-targets --locked
    if ($LASTEXITCODE -ne 0) { throw 'Development build failed.' }

    $binary = Join-Path $PWD 'target/debug/noryx-uptime-tools.exe'
    $output = Join-Path $PWD 'target/debug/quick-dev-assets.json'
    $process = Start-Process -FilePath $binary -ArgumentList '--verify-assets' -WindowStyle Hidden -RedirectStandardOutput $output -PassThru
    if (-not $process.WaitForExit(30000)) {
        $process.Kill()
        throw 'Development asset verification timed out.'
    }
    if ($process.ExitCode -ne 0) { throw 'Development asset verification failed.' }
    $assets = Get-Content -LiteralPath $output -Raw | ConvertFrom-Json
    if ($assets.version -ne $tools.version -or -not $assets.preview_tools -or -not $assets.dev_build -or -not $assets.exe_icon_resource) {
        throw 'Expected the local DEV application with diagnostics and embedded icons.'
    }
    Write-Output "Quick DEV v$($assets.version)  $binary"
} finally {
    Pop-Location
}
