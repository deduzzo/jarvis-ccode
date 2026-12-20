# Crea il pacchetto per Windows: target\pacchetti\jarvis-ccode-X.Y.Z-windows-ARCH.zip e il suo .sha256.
# Dentro, la cartella portatile: i quattro programmi (finestra, custode, `regia`, ponte del telefono)
# e installa.ps1, che la copia in %LOCALAPPDATA%\Programs\Jarvis CCode e crea il collegamento nel
# menu Start. Senza firma per ora (decisione dell'utente): la prima volta compare SmartScreen.
# Il nome è quello che cerca l'aggiornamento (finestra/src/aggiornamenti.rs, `pacchetto`).
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..\..')
$V = (Select-String -Path Cargo.toml -Pattern '^version = "(.*)"' | Select-Object -First 1).Matches[0].Groups[1].Value
$Arch = if ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') { 'aarch64' } else { 'x86_64' }
$Nome = "jarvis-ccode-$V-windows-$Arch"
$Out = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
if ($env:REGIA_SENZA_COMPILARE -ne '1') {
  cargo build --release -p finestra -p custode -p ponte
  if ($LASTEXITCODE -ne 0) { throw 'compilazione non riuscita' }
}
$Pacchetti = 'target\pacchetti'
$D = Join-Path $Pacchetti $Nome
Remove-Item -Recurse -Force $D, "$D.zip", "$D.zip.sha256" -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $D | Out-Null
foreach ($b in 'regia-finestra', 'regia-custode', 'regia', 'jarvis-ponte') {
  Copy-Item (Join-Path $Out "release\$b.exe") $D
}
Copy-Item crates\finestra\risorse\icona.svg (Join-Path $D 'jarvis-ccode.svg')
$Installa = @'
# Installa Jarvis CCode per questo utente in %LOCALAPPDATA%\Programs\Jarvis CCode, con il
# collegamento nel menu Start. Chiudi prima Jarvis CCode.
$ErrorActionPreference = 'Stop'
if (Get-Process regia-finestra -ErrorAction SilentlyContinue) { throw 'Jarvis CCode è aperta: chiudila e riprova' }
# Il custode in uso si ferma: le sessioni riprendono al prossimo avvio.
Get-Process regia-custode -ErrorAction SilentlyContinue | Stop-Process -Force
$Dest = Join-Path $env:LOCALAPPDATA 'Programs\Jarvis CCode'
Remove-Item -Recurse -Force "$Dest.nuova", "$Dest.vecchia" -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force "$Dest.nuova" | Out-Null
Copy-Item (Join-Path $PSScriptRoot '*') "$Dest.nuova" -Exclude 'installa.ps1'
if (Test-Path $Dest) { Move-Item $Dest "$Dest.vecchia" }
Move-Item "$Dest.nuova" $Dest
Remove-Item -Recurse -Force "$Dest.vecchia" -ErrorAction SilentlyContinue
$Menu = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Jarvis CCode.lnk'
$Shell = New-Object -ComObject WScript.Shell
$L = $Shell.CreateShortcut($Menu)
$L.TargetPath = Join-Path $Dest 'regia-finestra.exe'
$L.WorkingDirectory = $Dest
$L.Save()
Write-Host "Jarvis CCode installata in ${Dest}: la trovi nel menu Start."
'@
# Con il BOM: Windows PowerShell 5 legge gli accenti giusti solo così.
[IO.File]::WriteAllText((Join-Path (Resolve-Path $D) 'installa.ps1'), $Installa, (New-Object System.Text.UTF8Encoding $true))
Compress-Archive -Path $D -DestinationPath "$D.zip"
$H = (Get-FileHash -Algorithm SHA256 "$D.zip").Hash.ToLower()
"$H  $Nome.zip" | Set-Content -Encoding ASCII "$D.zip.sha256"
Write-Host "$D.zip"
