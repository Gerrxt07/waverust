# Cross-platform tests for the actual activation/download functions, without GUI/network.
$ErrorActionPreference = 'Stop'
$tokens = $null
$errors = $null
$source = Join-Path $PSScriptRoot 'maintenance-windows.ps1'
$ast = [Management.Automation.Language.Parser]::ParseFile($source, [ref]$tokens, [ref]$errors)
if ($errors.Count) { throw ($errors | Out-String) }
foreach ($name in @('Activate', 'Fetch')) {
    $definition = $ast.Find({param($node) $node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq $name }, $true)
    if (-not $definition) { throw "Missing function $name" }
    Invoke-Expression $definition.Extent.Text
}
$root = Join-Path ([IO.Path]::GetTempPath()) ('WaveRust-test-' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $root | Out-Null
try {
    $active = Join-Path $root 'active'
    $stage = Join-Path $root 'stage'
    New-Item -ItemType Directory -Path $active, $stage | Out-Null
    'old' | Set-Content -LiteralPath (Join-Path $active 'version')
    'new' | Set-Content -LiteralPath (Join-Path $stage 'version')
    Activate $stage $active
    if ((Get-Content -LiteralPath (Join-Path $active 'version')) -ne 'new') { throw 'Activation failed' }
    $failed = $false
    try { Activate (Join-Path $root 'missing-stage') $active } catch { $failed = $true }
    if (-not $failed -or (Get-Content -LiteralPath (Join-Path $active 'version')) -ne 'new') { throw 'Rollback failed' }
    New-Item -ItemType Directory -Path "$active.previous" | Out-Null
    $failed = $false
    try { Activate $stage $active } catch { $failed = $true }
    if (-not $failed -or -not (Test-Path -LiteralPath $active)) { throw 'Backup protection failed' }
    $failed = $false
    try { Fetch 'http://example.org/payload' (Join-Path $root 'bad') '00' } catch { $failed = $true }
    if (-not $failed) { throw 'URL protection failed' }
    $script:Downloader = 'curl.exe'
    function curl.exe { $global:LASTEXITCODE = 1 }
    $failed = $false
    try { Fetch 'https://github.com/example/file' (Join-Path $root 'bad') '00' } catch { $failed = $true }
    if (-not $failed -or -not (Test-Path -LiteralPath $active)) { throw 'Offline failure protection failed' }
    function curl.exe {
        $index = [Array]::IndexOf($args, '--output')
        if ($index -lt 0) { throw 'Test downloader missing output path' }
        [IO.File]::WriteAllText($args[$index + 1], 'fixture')
        $global:LASTEXITCODE = 0
    }
    $failed = $false
    try { Fetch 'https://github.com/example/file' (Join-Path $root 'bad-hash') ('0' * 64) } catch { $failed = $true }
    if (-not $failed -or (Get-Content -LiteralPath (Join-Path $active 'version')) -ne 'new') { throw 'Checksum mismatch protection failed' }
    $fixtureHash = (Get-FileHash -LiteralPath (Join-Path $root 'bad-hash')).Hash
    Fetch 'https://github.com/example/file' (Join-Path $root 'good-hash') $fixtureHash
    Write-Output 'PASS: syntax, activation, rollback, backup protection, URL protection, offline failure, checksum mismatch and verified download' 
} finally { Remove-Item -LiteralPath $root -Recurse -Force }
