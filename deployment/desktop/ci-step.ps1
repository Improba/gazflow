# Exécute une étape, garde son journal et en résume l'issue dans une annotation,
# lisible sans télécharger les journaux.
param([Parameter(Mandatory)][string]$Name, [Parameter(Mandatory)][scriptblock]$Step)

$root = (Get-Location).Path
$log = Join-Path $root "desktop/essai/$Name.log"
New-Item -ItemType Directory -Force (Split-Path $log) | Out-Null
$failure = $null
$global:LASTEXITCODE = 0
$env:PYTHONUTF8 = "1"
[Console]::OutputEncoding = [Text.Encoding]::UTF8
try {
  & $Step 2>&1 | ForEach-Object { "$_" } | Tee-Object -FilePath $log
  if ($LASTEXITCODE -ne 0) { $failure = "code $LASTEXITCODE" }
} catch {
  $failure = "$_"
}
Set-Location $root
$lines = @(Get-Content $log -ErrorAction SilentlyContinue |
  Where-Object { $_ -notmatch '^\s*(Compiling|Downloaded|Downloading|Checking) ' } | Select-Object -Last 45)
$summary = ($lines -join "`n") + "`n$failure"
if ($summary.Length -gt 3800) { $summary = $summary.Substring($summary.Length - 3800) }
$summary = $summary.Replace('%', '%25').Replace("`r", '').Replace("`n", '%0A')
if ($failure) {
  Write-Output "::error title=$Name::$summary"
  exit 1
}
Write-Output "::notice title=$Name::$summary"
