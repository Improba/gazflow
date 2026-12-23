# Installe l'application pour l'utilisateur courant, la pilote, puis la désinstalle.
$ErrorActionPreference = "Stop"
$setup = (Get-ChildItem desktop/dist/*.exe | Select-Object -First 1).FullName
Write-Output "Installateur $(Split-Path $setup -Leaf), $([math]::Round((Get-Item $setup).Length / 1MB)) Mo"
Start-Process $setup -ArgumentList "/S" -Wait
$dir = Join-Path $env:LOCALAPPDATA "GazFlow"
$app = Join-Path $dir "gazflow.exe"
if (-not (Test-Path $app)) { throw "application absente de $dir" }
Get-ChildItem (Join-Path $dir "moteur") | ForEach-Object { Write-Output "  moteur\$($_.Name)" }

$driver = Join-Path $env:EDGEWEBDRIVER "msedgedriver.exe"
$data = Join-Path $env:LOCALAPPDATA "fr.improba.gazflow"
# Aucun outil du runner dans le PATH de l'application, seulement Windows.
$python = (Get-Command python).Source
$path = $env:PATH
$env:PATH = "$env:SystemRoot\System32;$env:SystemRoot;$env:SystemRoot\System32\WindowsPowerShell\v1.0"
& $python deployment/desktop/try_app.py --app $app --driver $driver --log "$data\logs\moteur.log" --corpus docs/testing/corpus/synthetic/shapefile --out desktop/essai
$code = $LASTEXITCODE
$env:PATH = $path
if ($code -ne 0) { throw "essai de l'application en échec" }

Start-Process (Join-Path $dir "uninstall.exe") -ArgumentList "/S" -Wait
Start-Sleep 5
if (Test-Path $app) { throw "désinstallation incomplète" }
if (-not (Test-Path "$data\donnees\scenarios.db")) { throw "la désinstallation a supprimé les études" }
Write-Output "Désinstallation réussie, études conservées"
