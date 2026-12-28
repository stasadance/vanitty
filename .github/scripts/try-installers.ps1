# Installs the last release from old\, updates it with the installers in new\ like its
# updater would, and checks that one working Vanitty is left. Then uninstalls it.
$ErrorActionPreference = "Stop"

$uninstall = "Software\Microsoft\Windows\CurrentVersion\Uninstall\*"
function Get-Installed {
    Get-ItemProperty "HKCU:\$uninstall", "HKLM:\$uninstall", "HKLM:\$($uninstall -replace '^Software', 'Software\WOW6432Node')" -ErrorAction SilentlyContinue |
        Where-Object { $_.PSObject.Properties["DisplayName"] -and $_.DisplayName -eq "Vanitty" }
}

function Invoke-Installer([string]$program, [string[]]$arguments) {
    Write-Host "> $program $arguments"
    $process = Start-Process $program $arguments -PassThru
    if (-not $process.WaitForExit(180000)) { throw "$program doesn't finish" }
    # 3010 asks for a restart.
    if ($process.ExitCode -notin 0, 3010) { throw "$program failed with $($process.ExitCode)" }
}

function Assert-Installed([string]$program, [string]$version) {
    $found = @(Get-Installed)
    $found | Format-List DisplayName, DisplayVersion, PSPath | Out-Host
    if ($found.Count -ne 1) { throw "Vanitty is installed $($found.Count) times" }
    if ($found[0].DisplayVersion -ne $version) { throw "Installed $($found[0].DisplayVersion), not $version" }
    if (-not (Test-Path $program)) {
        Get-ItemProperty "HKLM:\Software\vanitty\Vanitty", "HKCU:\Software\vanitty\Vanitty" -ErrorAction SilentlyContinue | Out-Host
        throw "$program is missing"
    }
}

# The console host goes along with the program.
function Assert-ConsoleHost([string]$program) {
    foreach ($file in "conpty.dll", "x64\OpenConsole.exe", "LICENSE-OpenConsole.txt") {
        if (-not (Test-Path (Join-Path (Split-Path $program) $file))) { throw "$file is missing" }
    }
}

function Assert-Started([string]$program) {
    Start-Sleep 15
    $running = @(Get-Process vanitty -ErrorAction SilentlyContinue | Where-Object Path -eq $program)
    if ($running.Count -eq 0) { throw "The update didn't start $program, or it stopped" }
    $console = Join-Path (Split-Path $program) "x64\OpenConsole.exe"
    if (-not (Get-Process OpenConsole -ErrorAction SilentlyContinue | Where-Object Path -eq $console)) {
        throw "Vanitty doesn't use $console"
    }
    $running | Stop-Process -Force
    Start-Sleep 2
}

function Assert-Gone([string]$program) {
    # The uninstaller goes on in a copy of itself.
    for ($i = 0; $i -lt 30 -and ((Test-Path (Split-Path $program)) -or @(Get-Installed).Count); $i++) { Start-Sleep 1 }
    $folder = Split-Path $program
    if ((Test-Path $folder) -or @(Get-Installed).Count) {
        Get-ChildItem $folder -Recurse -ErrorAction SilentlyContinue | Out-Host
        throw "Uninstalling left something behind"
    }
}

# The PATH as the registry has it, with its %variables%. Null when there's none.
function Get-RegistryPath($root, [string]$key) {
    $root.OpenSubKey($key).GetValue("Path", $null, "DoNotExpandEnvironmentNames")
}
function Get-UserPath { Get-RegistryPath ([Microsoft.Win32.Registry]::CurrentUser) "Environment" }
function Get-MachinePath {
    Get-RegistryPath ([Microsoft.Win32.Registry]::LocalMachine) "SYSTEM\CurrentControlSet\Control\Session Manager\Environment"
}
function Set-UserPath($path) {
    $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey("Environment", $true)
    if ($null -eq $path) { $key.DeleteValue("Path", $false) } else { $key.SetValue("Path", $path, "ExpandString") }
}

# A new shell finds the vanitty command, once, and nothing else on the PATH changed.
function Assert-Command([string]$program, [string]$path, [string]$before, [string]$version) {
    $folder = Split-Path $program
    $rest = @($path -split ";" | Where-Object { $_.TrimEnd("\") -ne $folder }) -join ";"
    $count = @($path -split ";" | Where-Object { $_.TrimEnd("\") -eq $folder }).Count
    if ($count -ne 1) { throw "$folder is on the PATH $count times: $path" }
    if ($rest.TrimEnd(";") -ne $before.TrimEnd(";")) { throw "The PATH was '$before' and is now '$path'" }
    $inherited = $env:Path
    $env:Path = [Environment]::ExpandEnvironmentVariables($path)
    $printed = (vanitty --version | Out-String).Trim()
    $env:Path = $inherited
    if ($printed -ne "vanitty $version") { throw "vanitty --version printed '$printed'" }
}

function Get-One([string]$pattern) {
    $files = @(Get-ChildItem $pattern)
    if ($files.Count -ne 1) { throw "$pattern matches $($files.Count) files" }
    $files[0].FullName
}
function Get-Version([string]$file) { (Split-Path $file -Leaf).Split("_")[1] }

# First, because it installs where a setup .exe did before.
Write-Host "::group::.msi"
$old = Get-One "old\*.msi"
$new = Get-One "new\*.msi"
$program = "$env:ProgramFiles\Vanitty\vanitty.exe"
$path = Get-MachinePath
Invoke-Installer msiexec "/i", "`"$old`"", "/qn"
Assert-Installed $program (Get-Version $old)
Invoke-Installer msiexec "/i", "`"$new`"", "/passive", "/promptrestart", "AUTOLAUNCHAPP=True"
Assert-Installed $program (Get-Version $new)
Assert-ConsoleHost $program
Assert-Command $program (Get-MachinePath) $path (Get-Version $new)
Assert-Started $program
Invoke-Installer msiexec "/x", "`"$new`"", "/qn"
Assert-Gone $program
if ((Get-MachinePath).TrimEnd(";") -ne $path.TrimEnd(";")) { throw "Uninstalling left the PATH as $(Get-MachinePath)" }
Write-Host "::endgroup::"

Write-Host "::group::Setup .exe"
$old = Get-One "old\*-setup.exe"
$new = Get-One "new\*-setup.exe"
$program = "$env:LOCALAPPDATA\Vanitty\vanitty.exe"
# Longer than the 1024 characters an NSIS string holds, as developers' often are.
$path = "%USERPROFILE%\bin" + (-join (1..40 | ForEach-Object { ";C:\Users\someone\AppData\Local\Programs\Tool$_" }))
Set-UserPath $path
Invoke-Installer $old "/S"
Assert-Installed $program (Get-Version $old)
Invoke-Installer $new "/P", "/UPDATE", "/R"
Assert-Installed $program (Get-Version $new)
Assert-ConsoleHost $program
Assert-Command $program (Get-UserPath) $path (Get-Version $new)
Assert-Started $program
Invoke-Installer "$env:LOCALAPPDATA\Vanitty\uninstall.exe" "/S"
Assert-Gone $program
if ((Get-UserPath) -ne $path) { throw "Uninstalling left the PATH as $(Get-UserPath)" }

# Not every user has a PATH of their own.
Set-UserPath $null
Invoke-Installer $new "/S"
Assert-Command $program (Get-UserPath) "" (Get-Version $new)
Invoke-Installer "$env:LOCALAPPDATA\Vanitty\uninstall.exe" "/S"
Assert-Gone $program
Write-Host "::endgroup::"
