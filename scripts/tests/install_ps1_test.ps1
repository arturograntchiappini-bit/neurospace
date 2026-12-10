# Test for scripts/install.ps1. Windows PowerShell 5.1:
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts/tests/install_ps1_test.ps1
# Everything runs under a throw-away NEUROSPACE_TEST_ROOT (its path contains a space), so the real
# install, Start menu, user PATH and uninstall key are never touched. The fake releases hold stub
# exes (copies of small system exes) and are served through the test-only NEUROSPACE_BASE_URL.
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$script = Join-Path $repo 'scripts\install.ps1'
$sys32 = Join-Path $env:SystemRoot 'System32'
# $env:TEMP can be an 8.3 short path (RUNNER~1); Windows APIs such as .lnk read-back return the long form.
Add-Type -Namespace Ns -Name Win -MemberDefinition '[System.Runtime.InteropServices.DllImport("kernel32.dll", CharSet = System.Runtime.InteropServices.CharSet.Unicode)] public static extern uint GetLongPathName(string s, System.Text.StringBuilder b, uint n);'
function Get-LongPath([string]$p) {
    $b = New-Object System.Text.StringBuilder 1024
    if ([Ns.Win]::GetLongPathName($p, $b, 1024) -eq 0) { return $p }
    return $b.ToString()
}
$root = Join-Path $env:TEMP ('ns test root ' + [guid]::NewGuid().ToString('N'))
[void](New-Item -ItemType Directory -Force -Path $root)
$root = Get-LongPath $root
$dir = Join-Path $root 'Local\Programs\Neurospace'
$state = Join-Path $root 'Local\neurospace'
$lnk = Join-Path $root 'Roaming\Microsoft\Windows\Start Menu\Programs\Neurospace.lnk'
$pathFile = Join-Path $root 'user-path.txt'
$keyPath = 'HKCU:\Software\NeurospaceTest\Uninstall\Neurospace'
$msgBusy = 'Close Neurospace and run the command again'

function Assert([bool]$cond, [string]$msg, [string]$detail = '') {
    if (-not $cond) { throw "FAIL: $msg $detail" }
    Write-Host "ok - $msg"
}

# New-Release VERSION DIR EXE: a dummy zip (neurospace.exe, ns.exe, README.md) + SHA256SUMS + install.ps1.
function New-Release([string]$ver, [string]$to, [string]$exe) {
    $stage = Join-Path $to 'stage'
    New-Item -ItemType Directory -Force -Path $stage | Out-Null
    Copy-Item $exe (Join-Path $stage 'neurospace.exe')
    Copy-Item $exe (Join-Path $stage 'ns.exe')
    Set-Content (Join-Path $stage 'README.md') 'readme'
    $name = "neurospace-$ver-windows-x86_64.zip"
    Compress-Archive -Path (Join-Path $stage '*') -DestinationPath (Join-Path $to $name)
    Remove-Item $stage -Recurse -Force
    $hash = (Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path $to $name)).Hash.ToLower()
    [IO.File]::WriteAllText((Join-Path $to 'SHA256SUMS'), "$hash  $name`n")
    Copy-Item $script (Join-Path $to 'install.ps1')
}

# Invoke-Ps ARGS...: run a child Windows PowerShell with stdin redirected (no host input).
function Invoke-Ps([string[]]$PsArgs) {
    $ErrorActionPreference = 'Continue'
    $out = '' | & powershell -NoProfile -ExecutionPolicy Bypass @PsArgs 2>&1 | Out-String
    return [pscustomobject]@{ Code = $LASTEXITCODE; Out = $out }
}
function Invoke-Install([string[]]$A) { return (Invoke-Ps (@('-File', $script) + $A)) }

function Get-Hash([string]$f) { return (Get-FileHash -Algorithm SHA256 -LiteralPath $f).Hash }
function Use-Release([string]$d) { $env:NEUROSPACE_BASE_URL = $d }
function Get-PathCount { return @(([IO.File]::ReadAllText($pathFile) -split ';') | Where-Object { $_.TrimEnd('\') -eq $dir }).Count }
function Test-OneOfEach {
    Assert ((Get-PathCount) -eq 1) "exactly one PATH entry" ("path file: " + [IO.File]::ReadAllText($pathFile))
    Assert (@(Get-ChildItem (Split-Path $lnk) -Filter 'Neurospace*.lnk').Count -eq 1) 'exactly one shortcut'
    Assert (@(Get-ChildItem (Split-Path $keyPath) ).Count -eq 1) 'exactly one uninstall key'
    $left = @(Get-ChildItem (Split-Path $dir) -Force | Where-Object { $_.Name -ne 'Neurospace' } | ForEach-Object { $_.Name })
    Assert ($left.Count -eq 0) 'no .old/.new leftovers' ("found: " + ($left -join ', ') + "; inside .old: " + (@(Get-ChildItem "$dir.old" -Recurse -Force -ErrorAction SilentlyContinue | ForEach-Object { $_.FullName }) -join ', '))
}

try {
    New-Item -ItemType Directory -Force -Path $root | Out-Null
    $env:NEUROSPACE_TEST_ROOT = $root
    $r1 = Join-Path $root 'rel1'; $r2 = Join-Path $root 'rel2'; $r3 = Join-Path $root 'rel3'
    New-Item -ItemType Directory -Force -Path $r1, $r2, $r3 | Out-Null
    $stubA = Join-Path $sys32 'whoami.exe'; $stubB = Join-Path $sys32 'hostname.exe'
    New-Release '1.0.0' $r1 $stubA
    New-Release '1.0.1' $r2 $stubB
    New-Release '1.0.2' $r3 $stubA
    # r3 is tampered: its SHA256SUMS no longer matches the zip.
    [IO.File]::WriteAllText((Join-Path $r3 'SHA256SUMS'), (('0' * 64) + "  neurospace-1.0.2-windows-x86_64.zip`n"))

    # Upgrade over a 0.1.0 hand-copied install (no key, no shortcut, stray file).
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
    Set-Content (Join-Path $dir 'ns.exe') 'old'; Set-Content (Join-Path $dir 'neurospace.exe') 'old'
    Set-Content (Join-Path $dir 'stray.txt') 'old'
    Use-Release $r1
    $res = Invoke-Install @()
    Assert ($res.Code -eq 0) "install exits 0 ($($res.Out))"
    Assert ((Get-Hash "$dir\ns.exe") -eq (Get-Hash $stubA)) 'ns.exe replaced'
    Assert ((Get-Hash "$dir\neurospace.exe") -eq (Get-Hash $stubA)) 'neurospace.exe replaced'
    Assert (Test-Path "$dir\uninstall.ps1") 'uninstall.ps1 copied'
    Assert (-not (Test-Path "$dir\stray.txt")) 'old folder replaced wholesale'
    $target = (New-Object -ComObject WScript.Shell).CreateShortcut($lnk).TargetPath
    Assert ((Get-LongPath $target) -eq "$dir\neurospace.exe") 'shortcut points at neurospace.exe' "expected [$dir\neurospace.exe] actual [$target]"
    $k = Get-ItemProperty $keyPath
    Assert ($k.DisplayVersion -eq '1.0.0' -and $k.NoModify -eq 1 -and $k.NoRepair -eq 1) 'uninstall key values' "version [$($k.DisplayVersion)]"
    Assert ((Get-LongPath $k.InstallLocation) -eq $dir -and (Get-LongPath $k.DisplayIcon) -eq "$dir\neurospace.exe") 'InstallLocation and DisplayIcon' "[$($k.InstallLocation)] [$($k.DisplayIcon)] expected [$dir]"
    $wantUs = "powershell -NoProfile -ExecutionPolicy Bypass -File `"$dir\uninstall.ps1`""
    Assert ($k.UninstallString -eq $wantUs) 'UninstallString' "expected [$wantUs] actual [$($k.UninstallString)]"
    Test-OneOfEach

    # Reinstall a newer version: still one of each.
    # An ns.exe running outside the install folder must not block the upgrade.
    $other = Join-Path $root 'other'
    New-Item -ItemType Directory -Force -Path $other | Out-Null
    Copy-Item (Join-Path $sys32 'ping.exe') "$other\ns.exe" -Force
    $outside = Start-Process -FilePath "$other\ns.exe" -ArgumentList '-t', '127.0.0.1' -WindowStyle Hidden -PassThru
    try {
        Use-Release $r2
        $res = Invoke-Install @('-Version', '1.0.1')
    } finally {
        Stop-Process -Id $outside.Id -Force -ErrorAction SilentlyContinue
        $outside.WaitForExit()
    }
    Assert ($res.Code -eq 0) "upgrade exits 0 ($($res.Out))"
    Assert ((Get-Hash "$dir\ns.exe") -eq (Get-Hash $stubB)) 'upgrade replaced ns.exe'
    Assert ((Get-ItemProperty $keyPath).DisplayVersion -eq '1.0.1') 'key shows the new version'
    Test-OneOfEach

    # Tampered checksum: error, previous install untouched.
    Use-Release $r3
    $res = Invoke-Install @()
    Assert ($res.Code -ne 0 -and $res.Out -match 'checksum mismatch') 'tampered checksum refused'
    Assert ((Get-Hash "$dir\ns.exe") -eq (Get-Hash $stubB)) 'old files unchanged after a failed install'
    Assert ((Get-ItemProperty $keyPath).DisplayVersion -eq '1.0.1') 'key unchanged after a failed install'
    Test-OneOfEach

    # A running neurospace/ns from the install folder: refuse, change nothing.
    Copy-Item (Join-Path $sys32 'ping.exe') "$dir\ns.exe" -Force
    $busyHash = Get-Hash "$dir\ns.exe"
    $proc = Start-Process -FilePath "$dir\ns.exe" -ArgumentList '-t', '127.0.0.1' -WindowStyle Hidden -PassThru
    try {
        Use-Release $r1
        $res = Invoke-Install @()
        Assert ($res.Code -ne 0 -and $res.Out.Contains($msgBusy)) 'running ns.exe refuses with the exact message'
        Assert ($res.Out -match 'ns\.exe') 'the message names the running program'
        Assert ((Get-Hash "$dir\ns.exe") -eq $busyHash) 'nothing changed while in use'
    } finally {
        Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
        $proc.WaitForExit()
    }

    # -Purge without host input refuses and removes nothing.
    New-Item -ItemType Directory -Force -Path $state | Out-Null
    Set-Content (Join-Path $state 'sync.db') 'state'
    $res = Invoke-Install @('-Purge')
    Assert ($res.Code -ne 0 -and $res.Out -match 'interactive') '-Purge (alone, implies uninstall) refuses without input'
    Assert ((Test-Path "$dir\ns.exe") -and (Test-Path "$state\sync.db")) '-Purge refusal removed nothing'

    # A locked install folder: uninstall fails at the rename and leaves shortcut, key and PATH alone.
    $held = [IO.File]::Open("$dir\README.md", 'Open', 'Read', 'None')
    try {
        $res = Invoke-Install @('-Uninstall')
        Assert ($res.Code -ne 0) 'uninstall of a locked folder fails'
    } finally { $held.Close() }
    Assert ((Test-Path $dir) -and (Test-Path $lnk) -and (Test-Path $keyPath) -and (Get-PathCount) -eq 1) 'a failed uninstall left folder, shortcut, key and PATH in place'
    Test-OneOfEach

    # -Uninstall removes everything but the state folder.
    $res = Invoke-Install @('-Uninstall')
    Assert ($res.Code -eq 0) "uninstall exits 0 ($($res.Out))"
    Assert (-not (Test-Path $dir) -and -not (Test-Path $lnk) -and -not (Test-Path $keyPath)) 'folder, shortcut and key removed'
    Assert ((Get-PathCount) -eq 0) 'PATH entry removed'
    Assert (Test-Path "$state\sync.db") 'state folder kept'

    # Piped into Invoke-Expression: no script file, no parameters, defaults.
    Use-Release $r1
    $res = Invoke-Ps @('-Command', "Get-Content -Raw -LiteralPath '$script' | Invoke-Expression")
    Assert ($res.Code -eq 0) "iex install exits 0 ($($res.Out))"
    Assert ((Get-Hash "$dir\ns.exe") -eq (Get-Hash $stubA) -and (Test-Path "$dir\uninstall.ps1")) 'iex install put files and uninstall.ps1 in place'
    Test-OneOfEach

    # Piped installs read NEUROSPACE_VERSION / _UNINSTALL / _PURGE, then clear them from the session.
    $res = Invoke-Ps @('-Command', "`$env:NEUROSPACE_UNINSTALL = '1'; `$env:NEUROSPACE_VERSION = '1.0.0'; `$env:NEUROSPACE_PURGE = ''; Get-Content -Raw -LiteralPath '$script' | Invoke-Expression; Write-Output ('AFTER=[' + `$env:NEUROSPACE_UNINSTALL + '][' + `$env:NEUROSPACE_VERSION + ']')")
    Assert ($res.Code -eq 0 -and -not (Test-Path $dir)) "iex with NEUROSPACE_UNINSTALL uninstalls ($($res.Out))"
    Assert ($res.Out.Contains('AFTER=[][]')) 'the variables are cleared from the session' $res.Out
    $res = Invoke-Ps @('-Command', "Get-Content -Raw -LiteralPath '$script' | Invoke-Expression")
    Assert ($res.Code -eq 0 -and (Test-Path "$dir\uninstall.ps1")) "reinstall for the uninstall.ps1 check ($($res.Out))"

    # The installed uninstall.ps1 (what "Installed apps" runs) removes the install it lives in.
    $res = Invoke-Ps @('-File', "$dir\uninstall.ps1")
    Assert ($res.Code -eq 0 -and $res.Out.Contains('Removed Neurospace')) "uninstall.ps1 exits 0 and prints its result" "($($res.Out))"
    Assert (-not (Test-Path $dir) -and -not (Test-Path $keyPath)) 'uninstall.ps1 removed folder and key'
    Write-Host 'ALL PASS'
} catch {
    Write-Host $_.Exception.Message -ForegroundColor Red
    Write-Host $_.ScriptStackTrace
    $failed = $true
} finally {
    Remove-Item Env:NEUROSPACE_TEST_ROOT, Env:NEUROSPACE_BASE_URL -ErrorAction SilentlyContinue
    Remove-Item 'HKCU:\Software\NeurospaceTest' -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item $root -Recurse -Force -ErrorAction SilentlyContinue
}
if ($failed) { exit 1 }
