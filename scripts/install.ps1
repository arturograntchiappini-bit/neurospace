# Install, upgrade or remove Neurospace for the current user (no admin rights). Windows PowerShell 5.1+.
#   irm https://github.com/arturograntchiappini-bit/neurospace/releases/latest/download/install.ps1 | iex
# Options: -Version X.Y.Z   -Uninstall   -Purge
# Piped into iex there are no parameters: NEUROSPACE_VERSION=X.Y.Z, NEUROSPACE_UNINSTALL=1 and
# NEUROSPACE_PURGE=1 are read instead.
# Test-only: NEUROSPACE_BASE_URL overrides the download base (a local folder is copied);
# NEUROSPACE_TEST_ROOT redirects LOCALAPPDATA/APPDATA, the user PATH (a file) and the uninstall key.
param(
    [string]$Version = '',
    [switch]$Uninstall,
    [switch]$Purge
)

$NsSelf = $PSCommandPath   # empty when piped into iex
$NsVerRe = '^\d+\.\d+\.\d+[0-9A-Za-z.+-]*$'
$NsRepoUrl = 'https://github.com/arturograntchiappini-bit/neurospace/releases'

function Get-NsPaths {
    $root = $env:NEUROSPACE_TEST_ROOT
    if ($root) {
        $local = Join-Path $root 'Local'; $roam = Join-Path $root 'Roaming'
        $uninst = 'HKCU:\Software\NeurospaceTest\Uninstall'; $pathFile = Join-Path $root 'user-path.txt'
    } else {
        $local = $env:LOCALAPPDATA; $roam = $env:APPDATA
        $uninst = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall'; $pathFile = $null
    }
    if (-not $local -or -not $roam) { throw 'LOCALAPPDATA or APPDATA is not set' }
    return @{
        Dir      = Join-Path $local 'Programs\Neurospace'
        State    = Join-Path $local 'neurospace'
        Lnk      = Join-Path $roam 'Microsoft\Windows\Start Menu\Programs\Neurospace.lnk'
        Key      = Join-Path $uninst 'Neurospace'
        PathFile = $pathFile
    }
}

# The user PATH is read and written raw (REG_EXPAND_SZ keeps its %VARS%).
function Get-NsUserPath($p) {
    if ($p.PathFile) {
        if (Test-Path -LiteralPath $p.PathFile) { return [IO.File]::ReadAllText($p.PathFile).Trim() }
        return ''
    }
    $k = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey('Environment')
    try { return [string]$k.GetValue('Path', '', [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames) }
    finally { $k.Close() }
}

function Set-NsUserPath($p, [string]$value) {
    if ($p.PathFile) {
        [void][IO.Directory]::CreateDirectory((Split-Path -Parent $p.PathFile))
        [IO.File]::WriteAllText($p.PathFile, $value)
        return
    }
    $k = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey('Environment')
    try { $k.SetValue('Path', $value, [Microsoft.Win32.RegistryValueKind]::ExpandString) }
    finally { $k.Close() }
    # Setting and clearing a scratch variable makes Windows broadcast the environment change.
    [Environment]::SetEnvironmentVariable('NEUROSPACE_REFRESH', '1', 'User')
    [Environment]::SetEnvironmentVariable('NEUROSPACE_REFRESH', $null, 'User')
}

# Update-NsPath P DIR ADD: drop every spelling of DIR from the user PATH, then append it when ADD.
function Update-NsPath($p, [string]$dir, [bool]$add) {
    $keep = @(((Get-NsUserPath $p) -split ';') | Where-Object { $_ -ne '' -and $_.TrimEnd('\') -ne $dir.TrimEnd('\') })
    if ($add) { $keep += $dir }
    Set-NsUserPath $p ($keep -join ';')
}

function Get-NsFile([string]$base, [string]$name, [string]$dest) {
    if ($base -match '^https?://') {
        try { Invoke-WebRequest -UseBasicParsing -Uri ($base.TrimEnd('/') + '/' + $name) -OutFile $dest }
        catch { throw "download failed: $base/$name ($($_.Exception.Message))" }
    } else {
        $src = Join-Path $base $name
        if (-not (Test-Path -LiteralPath $src)) { throw "download failed: $src not found" }
        Copy-Item -LiteralPath $src -Destination $dest -Force
    }
}

function Assert-NsNotRunning([string]$dir) {
    $prefix = $dir.TrimEnd('\') + '\'
    $busy = @(Get-Process -Name neurospace, ns -ErrorAction SilentlyContinue |
        Where-Object { $_.Path -and $_.Path.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase) })
    if ($busy.Count -gt 0) {
        $names = ($busy | ForEach-Object { $_.ProcessName + '.exe' } | Sort-Object -Unique) -join ', '
        throw "Close Neurospace and run the command again ($names is running)"
    }
}

# The download base: the test override, else the release of VER, else the latest release.
function Get-NsBase([string]$ver) {
    if ($env:NEUROSPACE_BASE_URL) { return $env:NEUROSPACE_BASE_URL }
    if ($ver) { return "$NsRepoUrl/download/v$ver" }
    return "$NsRepoUrl/latest/download"
}

# Get-NsVerified BASE VER TMP: download the zip into TMP, check it against SHA256SUMS; returns the version.
function Get-NsVerified([string]$base, [string]$ver, [string]$tmp) {
    Get-NsFile $base 'SHA256SUMS' (Join-Path $tmp 'SHA256SUMS')
    $sums = @(Get-Content -LiteralPath (Join-Path $tmp 'SHA256SUMS'))
    if (-not $ver) {
        foreach ($l in $sums) { if ($l -match 'neurospace-(.+)-windows-x86_64\.zip\s*$') { $ver = $Matches[1]; break } }
    }
    if (-not $ver) { throw 'SHA256SUMS lists no Windows zip' }
    if ($ver -notmatch $NsVerRe) { throw "invalid version '$ver' in SHA256SUMS" }
    $name = "neurospace-$ver-windows-x86_64.zip"
    $base = Get-NsBase $ver   # pin to the resolved version so a release published meanwhile cannot mix assets
    Get-NsFile $base $name (Join-Path $tmp $name)
    $want = $null
    foreach ($l in $sums) { if ($l -match '^([0-9a-fA-F]{64}) [ *](.+?)\s*$' -and $Matches[2] -eq $name) { $want = $Matches[1]; break } }
    if (-not $want) { throw "$name is not listed in SHA256SUMS" }
    if ((Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path $tmp $name)).Hash -ne $want) {
        throw "checksum mismatch for ${name}: nothing was installed"
    }
    return $ver
}

function New-NsShortcut([string]$lnk, [string]$target) {
    [void](New-Item -ItemType Directory -Force -Path (Split-Path -Parent $lnk))
    $s = (New-Object -ComObject WScript.Shell).CreateShortcut($lnk)
    $s.TargetPath = $target; $s.WorkingDirectory = Split-Path -Parent $target; $s.Description = 'Neurospace'
    $s.Save()
}

function Set-NsUninstallKey($p, [string]$ver) {
    [void](New-Item -Path $p.Key -Force)
    $vals = @{
        DisplayName     = 'Neurospace'
        DisplayVersion  = $ver
        Publisher       = 'Neurospace'
        DisplayIcon     = (Join-Path $p.Dir 'neurospace.exe')
        InstallLocation = $p.Dir
        UninstallString = 'powershell -NoProfile -ExecutionPolicy Bypass -File "' + (Join-Path $p.Dir 'uninstall.ps1') + '"'
    }
    foreach ($n in $vals.Keys) { [void](New-ItemProperty -Path $p.Key -Name $n -Value $vals[$n] -PropertyType String -Force) }
    foreach ($n in 'NoModify', 'NoRepair') { [void](New-ItemProperty -Path $p.Key -Name $n -Value 1 -PropertyType DWord -Force) }
}

# Install-NsFiles P SRC SELF: stage beside the install folder, then swap by renaming (old -> .old).
function Install-NsFiles($p, [string]$src, [string]$self) {
    $dir = $p.Dir; $new = "$dir.new"; $old = "$dir.old"
    foreach ($d in $new, $old) { if (Test-Path -LiteralPath $d) { Remove-Item -LiteralPath $d -Recurse -Force } }
    [void](New-Item -ItemType Directory -Force -Path $new)
    Get-ChildItem -LiteralPath $src | Copy-Item -Destination $new -Recurse -Force
    Copy-Item -LiteralPath $self -Destination (Join-Path $new 'uninstall.ps1') -Force
    if (Test-Path -LiteralPath $dir) {
        try { Move-Item -LiteralPath $dir -Destination $old }
        catch { Remove-Item -LiteralPath $new -Recurse -Force -ErrorAction SilentlyContinue; throw }
    }
    try { Move-Item -LiteralPath $new -Destination $dir }
    catch {
        if (Test-Path -LiteralPath $old) { Move-Item -LiteralPath $old -Destination $dir }
        throw
    }
    Remove-Item -LiteralPath $old -Recurse -Force -ErrorAction SilentlyContinue
}

function Install-Ns($p, [string]$ver) {
    $base = Get-NsBase $ver
    $tmp = Join-Path ([IO.Path]::GetTempPath()) ('neurospace-install-' + [guid]::NewGuid().ToString('N'))
    [void](New-Item -ItemType Directory -Path $tmp)
    try {
        $ver = Get-NsVerified $base $ver $tmp
        $base = Get-NsBase $ver
        $self = Join-Path $tmp 'install.ps1'
        if ($NsSelf) { Copy-Item -LiteralPath $NsSelf -Destination $self } else { Get-NsFile $base 'install.ps1' $self }
        Expand-Archive -LiteralPath (Join-Path $tmp "neurospace-$ver-windows-x86_64.zip") -DestinationPath (Join-Path $tmp 'x') -Force
        $exe = Get-ChildItem -LiteralPath (Join-Path $tmp 'x') -Recurse -Filter 'neurospace.exe' | Select-Object -First 1
        if (-not $exe -or -not (Test-Path -LiteralPath (Join-Path $exe.DirectoryName 'ns.exe'))) {
            throw 'the zip is missing neurospace.exe or ns.exe'
        }
        Assert-NsNotRunning $p.Dir
        Install-NsFiles $p $exe.DirectoryName $self
    } finally {
        Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue
    }
    New-NsShortcut $p.Lnk (Join-Path $p.Dir 'neurospace.exe')
    Update-NsPath $p $p.Dir $true
    Set-NsUninstallKey $p $ver
    Write-Host "Installed Neurospace $ver in $($p.Dir)"
    Write-Host 'Start it from the Start menu (Neurospace), or open a new terminal and run: neurospace   or   ns --help'
}

function Confirm-NsPurge([string]$state) {
    if ([Console]::IsInputRedirected) {
        throw '-Purge needs an interactive confirmation: run it from a PowerShell window, not from a pipe or a script'
    }
    if ((Read-Host "Delete the state folder $state (sync state and recovered unsaved text) ? Type yes to confirm") -ne 'yes') {
        throw 'not confirmed: nothing was removed'
    }
}

function Uninstall-Ns($p, [bool]$purge) {
    Assert-NsNotRunning $p.Dir
    if ($purge) { Confirm-NsPurge $p.State }
    $old = "$($p.Dir).old"
    foreach ($d in "$($p.Dir).new", $old) {
        if (Test-Path -LiteralPath $d) { Remove-Item -LiteralPath $d -Recurse -Force }
    }
    # Renaming first fails cleanly when a file is locked, before anything else is removed.
    # Directory.Move is one atomic rename on the same volume; Move-Item can fall back to copy+delete and leave a partial .old.
    if (Test-Path -LiteralPath $p.Dir) {
        try { [IO.Directory]::Move($p.Dir, $old) }
        catch { throw "cannot remove $($p.Dir), a file in it is in use: close Neurospace and any window open in that folder ($($_.Exception.Message))" }
    }
    if (Test-Path -LiteralPath $p.Lnk) { Remove-Item -LiteralPath $p.Lnk -Force }
    if (Test-Path -LiteralPath $p.Key) { Remove-Item -LiteralPath $p.Key -Recurse -Force }
    Update-NsPath $p $p.Dir $false
    Remove-Item -LiteralPath $old -Recurse -Force -ErrorAction SilentlyContinue
    if ($purge) {
        if (Test-Path -LiteralPath $p.State) { Remove-Item -LiteralPath $p.State -Recurse -Force }
        Write-Host "Removed Neurospace and $($p.State)."
    } else {
        Write-Host "Removed Neurospace. Your vaults and $($p.State) were left alone."
    }
}

# uninstall.ps1 lives in the folder it deletes: run a temporary copy instead. Returns the exit code.
function Invoke-NsUninstallFromCopy([bool]$purge) {
    $tmpScript = Join-Path ([IO.Path]::GetTempPath()) "neurospace-uninstall-$PID.ps1"
    Copy-Item -LiteralPath $NsSelf -Destination $tmpScript -Force
    $a = "-NoProfile -ExecutionPolicy Bypass -File `"$tmpScript`" -Uninstall"
    if ($purge) { $a += ' -Purge' }
    # Start-Process (not &) so the child keeps the console: its output and prompts stay visible.
    $proc = Start-Process -FilePath 'powershell' -ArgumentList $a -Wait -NoNewWindow -PassThru
    $code = $proc.ExitCode
    Remove-Item -LiteralPath $tmpScript -Force -ErrorAction SilentlyContinue
    return $code
}

# Returns 0 or 1 (never calls exit: piped into iex that would close the user's window).
function Invoke-NsMain([string]$ver, [bool]$uninstall, [bool]$purge) {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'
    try {
        [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
        if (-not $ver) { $ver = $env:NEUROSPACE_VERSION }
        if ($env:NEUROSPACE_UNINSTALL -eq '1') { $uninstall = $true }
        if ($env:NEUROSPACE_PURGE -eq '1') { $purge = $true }
        Remove-Item Env:NEUROSPACE_VERSION, Env:NEUROSPACE_UNINSTALL, Env:NEUROSPACE_PURGE -ErrorAction SilentlyContinue
        if ($purge) { $uninstall = $true }   # like install.sh: --purge implies --uninstall
        if ($NsSelf -and (Split-Path -Leaf $NsSelf) -eq 'uninstall.ps1') { $uninstall = $true }
        if ($ver -and $ver -notmatch $NsVerRe) { throw "invalid version '$ver' (expected X.Y.Z)" }
        $p = Get-NsPaths
        if (-not $uninstall) { Install-Ns $p $ver; return 0 }
        if ($NsSelf -and $NsSelf.StartsWith($p.Dir.TrimEnd('\') + '\', [StringComparison]::OrdinalIgnoreCase)) {
            return (Invoke-NsUninstallFromCopy $purge)
        }
        Uninstall-Ns $p $purge
        return 0
    } catch {
        Write-Host $_.Exception.Message -ForegroundColor Red
        return 1
    }
}

$NsExit = @(Invoke-NsMain $Version $Uninstall.IsPresent $Purge.IsPresent)[-1]
if ($NsExit -ne 0) {
    if ($NsSelf) { exit $NsExit }
    $global:LASTEXITCODE = $NsExit
}
