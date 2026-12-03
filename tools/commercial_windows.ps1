$ErrorActionPreference='Stop'
Set-Location (Join-Path $PSScriptRoot '..')
foreach ($name in @('COFFRE_LICENSE_PUBKEY','COFFRE_UPDATE_URL','COFFRE_UPDATE_PUBKEY','TAURI_SIGNING_PRIVATE_KEY','WINDOWS_SIGN_THUMBPRINT','WINDOWS_TIMESTAMP_URL')){
    if (![Environment]::GetEnvironmentVariable($name)){throw "Configuration commerciale absente : $name"}
}
if ($env:COFFRE_TEST_LICENSE -or $env:COFFRE_TEST_PFX -or $env:COFFRE_LOCAL_UPDATE_CA){throw 'Retirer les identités de test pour la distribution'}
$env:COFFRE_COMMERCIAL='1'
$dir=New-Item -ItemType Directory -Force .build/commercial
$cfg=@{plugins=@{updater=@{pubkey=$env:COFFRE_UPDATE_PUBKEY;endpoints=@($env:COFFRE_UPDATE_URL)}};bundle=@{createUpdaterArtifacts=$true;windows=@{signCommand=@{cmd='powershell.exe';args=@('-NoProfile','-ExecutionPolicy','Bypass','-File',(Resolve-Path 'tools/sign_windows.ps1').Path,'%1')}}}}
$file=Join-Path $dir.FullName 'tauri.release.json'
[IO.File]::WriteAllText($file,($cfg|ConvertTo-Json -Depth 8))
& node_modules/.bin/tauri.cmd build --config $file
if ($LASTEXITCODE){exit $LASTEXITCODE}
$installer=Get-ChildItem src-tauri/target/release/bundle/nsis/*-setup.exe | Sort-Object LastWriteTime -Descending | Select-Object -First 1
if ((Get-AuthenticodeSignature -LiteralPath $installer.FullName).Status -ne 'Valid'){throw 'Signature Windows non reconnue'}
