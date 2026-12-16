<#
.SYNOPSIS
  Windows firewall rules for VisualDocDir (ENV-008): no network for the
  VisualDocDir programs - and only for them.

.DESCRIPTION
  Adds one outbound "block" rule per program (rule group "VisualDocDir"),
  bound to the full path of the program. Only these programs are affected:
  VS Code, Edge/WebView2, Git, Docker and every other program keep their
  network. Loopback connections (127.0.0.1, the app's own server) are not
  filtered by the Windows firewall, so the app keeps working.

  Without -Program the programs next to this script are used
  (VisualDocDir.exe and vdd-lsp.exe of the standalone package). Rules of the
  group whose program no longer exists (older versions after an update) are
  removed. Needs administrator rights; without them the script asks for
  elevation (UAC) and runs itself again.

  Several programs: -Program "C:\a.exe;C:\b.exe" (separated by ';').

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File vdd-firewall.ps1
  powershell -ExecutionPolicy Bypass -File vdd-firewall.ps1 -List
  powershell -ExecutionPolicy Bypass -File vdd-firewall.ps1 -Remove

  dd:urn:uuid:e6d11bb6-43b5-4ac1-a1f7-91f322b77400?rel=implement
#>
[CmdletBinding()]
param(
  [string[]]$Program,
  [switch]$Remove,
  [switch]$List,
  [switch]$NoElevate
)
$ErrorActionPreference = 'Stop'
$Group = 'VisualDocDir'

# Rules of the group with their program.
function Get-VddRules {
  foreach ($rule in @(Get-NetFirewallRule -Group $Group -ErrorAction SilentlyContinue)) {
    $app = ($rule | Get-NetFirewallApplicationFilter).Program
    [pscustomobject]@{ Rule = $rule; Program = $app }
  }
}

if ($List) {
  foreach ($r in Get-VddRules) {
    '{0} {1} {2}' -f $r.Rule.Direction, $r.Rule.Action, $r.Program
  }
  exit 0
}

$explicit = [bool]$Program
if ($explicit) {
  $Program = @($Program | ForEach-Object { $_ -split ';' } | Where-Object { $_ })
} else {
  $Program = @('VisualDocDir.exe', 'vdd-app.exe', 'vdd-lsp.exe') | ForEach-Object { Join-Path $PSScriptRoot $_ } | Where-Object { Test-Path -LiteralPath $_ -PathType Leaf }
}
$Program = @($Program | ForEach-Object {
    if (-not (Test-Path -LiteralPath $_ -PathType Leaf)) { throw "program not found: $_" }
    (Resolve-Path -LiteralPath $_).ProviderPath
  })
if (-not $Remove -and $Program.Count -eq 0) {
  Write-Error 'no VisualDocDir program found next to the script; pass -Program'
  exit 1
}

$identity = [Security.Principal.WindowsIdentity]::GetCurrent()
$admin = (New-Object Security.Principal.WindowsPrincipal($identity)).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $admin) {
  if ($NoElevate) {
    Write-Error 'administrator rights needed'
    exit 1
  }
  $argList = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$PSCommandPath`"", '-NoElevate')
  if ($Remove) { $argList += '-Remove' }
  if ($Program.Count -gt 0) { $argList += @('-Program', "`"$($Program -join ';')`"") }
  $p = Start-Process -FilePath 'powershell.exe' -ArgumentList $argList -Verb RunAs -Wait -PassThru
  exit $p.ExitCode
}

$keys = @($Program | ForEach-Object { $_.ToLowerInvariant() })
foreach ($r in Get-VddRules) {
  $path = [Environment]::ExpandEnvironmentVariables([string]$r.Program)
  $stale = -not $path -or -not (Test-Path -LiteralPath $path -PathType Leaf)
  $same = $keys -contains $path.ToLowerInvariant()
  # -Remove without -Program: all rules of the group.
  $all = $Remove -and -not $explicit
  if ($stale -or $same -or $all) {
    $r.Rule | Remove-NetFirewallRule
    if ($Remove -or $stale) { "removed: $path" }
  }
}
if ($Remove) { exit 0 }

foreach ($p in $Program) {
  $name = Split-Path -Leaf $p
  New-NetFirewallRule -DisplayName "VisualDocDir: no network for $name" -Group $Group -Direction Outbound -Action Block -Program $p -Profile Any `
    -Description "Blocks outbound connections of $p (VisualDocDir offline protection, ENV-008). Other programs are not affected." | Out-Null
  "blocked: $p"
}
exit 0
