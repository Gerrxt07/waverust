param(
    [ValidateSet('install','update','tools','stems')][string]$Mode = 'install',
    [ValidateSet('en','de')][string]$Language = 'en',
    [string]$Executable,
    [string]$DataDirectory,
    [string]$CurrentVersion = '0.4.5'
)
$ErrorActionPreference = 'Stop'
$script:Downloader = Join-Path $env:SystemRoot 'System32\curl.exe'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.IO.Compression.FileSystem
function Text($en, $de) { if ($Language -eq 'de') { $de } else { $en } }
function Ask($message) {
    [Windows.Forms.MessageBox]::Show($message, 'WaveRust', 'OKCancel', 'Information') -eq 'OK'
}
function Fetch($url, $path, $hash) {
    if (-not $url.StartsWith('https://github.com/')) { throw 'Unexpected download URL' }
    & $script:Downloader --fail --location --proto '=https' --connect-timeout 15 --max-time 600 --max-filesize 536870912 --output $path $url
    if ($LASTEXITCODE -ne 0) { throw 'Download failed. Check your internet connection.' }
    if ((Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash -ne $hash) { throw 'Checksum mismatch. Nothing was installed.' }
}
function Activate($stage, $destination) {
    $backup = "$destination.previous"
    if (Test-Path -LiteralPath $backup) { throw 'A previous installation backup exists. Resolve it before retrying.' }
    $hadOld = Test-Path -LiteralPath $destination
    if ($hadOld) { Move-Item -LiteralPath $destination -Destination $backup }
    try { Move-Item -LiteralPath $stage -Destination $destination }
    catch {
        if ($hadOld) { Move-Item -LiteralPath $backup -Destination $destination }
        throw
    }
    if ($hadOld) { Remove-Item -LiteralPath $backup -Recurse -Force }
}
if (-not $DataDirectory) { $DataDirectory = Join-Path $env:APPDATA 'WaveRust' }
$install = Join-Path $env:LOCALAPPDATA 'Programs\WaveRust'
$work = $null
$lock = $null
try {
    $message = switch ($Mode) {
        'tools' { Text 'Install optional download tools (about 70 MB)? Internet required. Cancel now to keep the current setup.' 'Optionale Download-Werkzeuge installieren (ca. 70 MB)? Internet nötig. Abbrechen behält die aktuelle Einrichtung.' }
        'stems' { Text 'Install Python 3.12 if needed, Demucs 4.0.1 and PyTorch 2.8.0? This can download several GB. Includes the htdemucs model for offline separation.' 'Python 3.12 falls nötig, Demucs 4.0.1 und PyTorch 2.8.0 installieren? Mehrere GB Download möglich. Enthält das htdemucs-Modell für Offline-Trennung.' }
        default { Text "Install / update WaveRust in $install ? Projects and settings remain in AppData. Close WaveRust before continuing." "WaveRust in $install installieren / aktualisieren? Projekte und Einstellungen bleiben in AppData. WaveRust vor dem Fortfahren schließen." }
    }
    if (-not (Ask $message)) { exit 0 }
    New-Item -ItemType Directory -Force -Path $DataDirectory | Out-Null
    $workRoot = $DataDirectory
    if ($Mode -eq 'install' -or $Mode -eq 'update') {
        $workRoot = Split-Path $install
        New-Item -ItemType Directory -Force -Path $workRoot | Out-Null
    }
    $lock = [IO.File]::Open((Join-Path $workRoot 'WaveRust-setup.lock'), 'OpenOrCreate', 'ReadWrite', 'None')
    $work = Join-Path $workRoot ('Setup-' + [Guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $work | Out-Null
    if ($Mode -eq 'tools') {
        $stage = Join-Path $work 'Download Tools'
        New-Item -ItemType Directory -Path $stage | Out-Null
        Fetch 'https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.12/yt-dlp.exe' (Join-Path $stage 'yt-dlp.exe') '4ecf269cf8d492df9a1e5c8b52658a2b531bb18cb7739045229707fa3d8c76b6'
        $zip = Join-Path $work 'deno.zip'
        Fetch 'https://github.com/denoland/deno/releases/download/v2.9.10/deno-x86_64-pc-windows-msvc.zip' $zip 'a450f28de01bcad49005eb4a1963883e871c19a0a1f642292882e5d079f3482d'
        $archive = [IO.Compression.ZipFile]::OpenRead($zip)
        try {
            $entry = $archive.GetEntry('deno.exe')
            if (-not $entry -or $entry.Length -gt 268435456) { throw 'Unexpected Deno archive' }
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, (Join-Path $stage 'deno.exe'))
        } finally { $archive.Dispose() }
        @'
yt-dlp 2026.12.12, GPLv3+: https://github.com/yt-dlp/yt-dlp/tree/2026.12.12
Deno v2.9.10, MIT: https://github.com/denoland/deno/tree/v2.9.10
'@ | Set-Content -LiteralPath (Join-Path $stage 'Third-party-tools.txt')
        Activate $stage (Join-Path $DataDirectory 'Download Tools')
    } elseif ($Mode -eq 'stems') {
        $uvZip = Join-Path $work 'uv.zip'
        Fetch 'https://github.com/astral-sh/uv/releases/download/0.14.0/uv-x86_64-pc-windows-msvc.zip' $uvZip '4599e5fcab7f4eb1c1524c2ead0a95f825971b5d32015cdc22477193b4b7e27f'
        $archive = [IO.Compression.ZipFile]::OpenRead($uvZip)
        $uv = Join-Path $work 'uv.exe'
        try {
            $entry = $archive.GetEntry('uv.exe')
            if (-not $entry -or $entry.Length -gt 134217728) { throw 'Unexpected uv archive' }
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $uv)
        } finally { $archive.Dispose() }
        $env:UV_PYTHON_INSTALL_DIR = Join-Path $DataDirectory 'Stem Python'
        $env:UV_CACHE_DIR = Join-Path $work 'cache'
        $env:UV_HTTP_TIMEOUT = '60'
        $stage = Join-Path $work 'Stem Separation'
        & $uv venv --managed-python --python 3.12 --relocatable $stage
        if ($LASTEXITCODE -ne 0) { throw 'Could not create private Python environment' }
        & $uv pip install --python (Join-Path $stage 'Scripts\python.exe') demucs==4.0.1 torch==2.8.0 torchaudio==2.8.0 soundfile
        if ($LASTEXITCODE -ne 0) { throw 'Stem runtime installation failed. Existing runtime retained.' }
        & (Join-Path $stage 'Scripts\python.exe') -c 'import demucs, torch, torchaudio, soundfile'
        if ($LASTEXITCODE -ne 0) { throw 'Stem runtime verification failed' }
        $env:TORCH_HOME = Join-Path $DataDirectory 'Stem Models'
        & (Join-Path $stage 'Scripts\python.exe') -c 'from demucs.pretrained import get_model; get_model("htdemucs")'
        if ($LASTEXITCODE -ne 0) { throw 'Stem model download failed. Existing runtime retained.' }
        'htdemucs' | Set-Content -LiteralPath (Join-Path $env:TORCH_HOME 'ready')
        Activate $stage (Join-Path $DataDirectory 'Stem Separation')
    } else {
        $stage = Join-Path $work 'WaveRust'
        New-Item -ItemType Directory -Path $stage | Out-Null
        if ($Mode -eq 'install') {
            Copy-Item -LiteralPath $Executable -Destination (Join-Path $stage 'WaveRust.exe')
            $version = $CurrentVersion
        } else {
            $release = Invoke-RestMethod -Uri 'https://api.github.com/repos/Gerrxt07/waverust/releases/latest' -Headers @{'User-Agent'='WaveRust'} -TimeoutSec 45
            if ($release.tag_name -notmatch '^v(\d+\.\d+\.\d+)$') { throw 'Unexpected release version' }
            $version = $Matches[1]
            if ([version]$version -le [version]$CurrentVersion) {
                [Windows.Forms.MessageBox]::Show((Text 'WaveRust is up to date.' 'WaveRust ist aktuell.'), 'WaveRust') | Out-Null
                exit 0
            }
            $asset = @($release.assets | Where-Object { $_.name -eq "WaveRust-$version-windows-x64.zip" })
            if ($asset.Count -ne 1 -or $asset[0].digest -notmatch '^sha256:([a-fA-F0-9]{64})$') { throw 'No verified Windows package available' }
            $hash = $Matches[1]
            if (-not $asset[0].browser_download_url.StartsWith('https://github.com/Gerrxt07/waverust/releases/download/')) { throw 'Unexpected release asset URL' }
            $zip = Join-Path $work 'release.zip'
            Fetch $asset[0].browser_download_url $zip $hash
            # Extract only the expected executable, never arbitrary archive paths or scripts.
            $archive = [IO.Compression.ZipFile]::OpenRead($zip)
            try {
                $entry = $archive.GetEntry('WaveRust/WaveRust.exe')
                if (-not $entry -or $entry.Length -gt 134217728) { throw 'Unexpected application archive' }
                [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, (Join-Path $stage 'WaveRust.exe'))
            } finally { $archive.Dispose() }
        }
        $userData = Join-Path $env:APPDATA 'WaveRust'
        if ($DataDirectory -ne $userData -and (Test-Path -LiteralPath (Join-Path $DataDirectory 'preferences.json'))) {
            New-Item -ItemType Directory -Force -Path $userData | Out-Null
            if (-not (Test-Path -LiteralPath (Join-Path $userData 'preferences.json'))) {
                Copy-Item -LiteralPath (Join-Path $DataDirectory 'preferences.json') -Destination (Join-Path $userData 'preferences.json')
            }
        }
        'WaveRust per-user installation' | Set-Content -LiteralPath (Join-Path $stage 'installed.txt')
        # Avoid replacing a running installation; no process is killed by setup.
        $running = @(Get-Process WaveRust -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq (Join-Path $install 'WaveRust.exe') })
        if ($running.Count -gt 0) { throw (Text 'Close WaveRust and retry setup.' 'WaveRust schließen und Setup erneut starten.') }
        New-Item -ItemType Directory -Force -Path (Split-Path $install) | Out-Null
        Activate $stage $install
        $shell = New-Object -ComObject WScript.Shell
        $shortcut = $shell.CreateShortcut((Join-Path ([Environment]::GetFolderPath('Programs')) 'WaveRust.lnk'))
        $shortcut.TargetPath = Join-Path $install 'WaveRust.exe'
        $shortcut.Save()
        @'
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms
if (-not (Test-Path -LiteralPath (Join-Path $PSScriptRoot 'installed.txt'))) { throw 'Not a WaveRust installation' }
if ([Windows.Forms.MessageBox]::Show('Remove WaveRust? Projects and settings will be kept. / WaveRust entfernen? Projekte und Einstellungen bleiben erhalten.', 'WaveRust', 'OKCancel') -ne 'OK') { exit }
$target = Join-Path $PSScriptRoot 'WaveRust.exe'
if (@(Get-Process WaveRust -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $target }).Count -gt 0) { throw 'Close WaveRust first / WaveRust zuerst schließen' }
Remove-Item -LiteralPath (Join-Path ([Environment]::GetFolderPath('Programs')) 'WaveRust.lnk') -ErrorAction SilentlyContinue
Remove-Item -LiteralPath 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\WaveRust' -ErrorAction SilentlyContinue
Remove-Item -LiteralPath $PSScriptRoot -Recurse -Force
'@ | Set-Content -LiteralPath (Join-Path $install 'Uninstall.ps1')
        $uninstall = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\WaveRust'
        New-Item -Path $uninstall -Force | Out-Null
        $uninstallCommand = 'powershell.exe -NoProfile -ExecutionPolicy Bypass -File "' + (Join-Path $install 'Uninstall.ps1') + '"'
        New-ItemProperty -Path $uninstall -Name UninstallString -Value $uninstallCommand -PropertyType String -Force | Out-Null
        New-ItemProperty -Path $uninstall -Name DisplayName -Value 'WaveRust' -PropertyType String -Force | Out-Null
        New-ItemProperty -Path $uninstall -Name DisplayVersion -Value $version -PropertyType String -Force | Out-Null
        New-ItemProperty -Path $uninstall -Name InstallLocation -Value $install -PropertyType String -Force | Out-Null
    }
    [Windows.Forms.MessageBox]::Show((Text 'Installation complete.' 'Installation abgeschlossen.'), 'WaveRust') | Out-Null
} catch {
    [Windows.Forms.MessageBox]::Show($_.Exception.Message, 'WaveRust', 'OK', 'Error') | Out-Null
    exit 1
} finally {
    if ($work -and (Test-Path -LiteralPath $work)) { Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue }
    if ($lock) { $lock.Dispose() }
}
