param([switch]$PreviousTestClient)
$ErrorActionPreference='Stop'
Set-Location (Join-Path $PSScriptRoot '..')
python tools/local_commerce.py
if ($LASTEXITCODE) {exit $LASTEXITCODE}
$dir=(Resolve-Path '.build/local-commerce').Path
$signer=Join-Path $dir 'update.key'
if (!(Test-Path -LiteralPath $signer)){
    & node_modules/.bin/tauri.cmd signer generate --ci -w $signer *> $null
    if ($LASTEXITCODE){throw 'Création de la clé de test impossible'}
}
$env:COFFRE_LICENSE_PUBKEY=[IO.File]::ReadAllText((Join-Path $dir 'license.pub'))
$env:COFFRE_UPDATE_PUBKEY=[IO.File]::ReadAllText("$signer.pub").Trim()
$env:COFFRE_UPDATE_URL='https://127.0.0.1:19876/latest.json'
$env:COFFRE_LOCAL_UPDATE_CA=[IO.File]::ReadAllText((Join-Path $dir 'ca.pem'))
$env:COFFRE_TEST_PFX=Join-Path $dir 'signer.pfx'
$env:TAURI_SIGNING_PRIVATE_KEY=$signer
$env:COFFRE_TEST_LICENSE=[IO.File]::ReadAllText((Join-Path $dir 'licence-test.txt')).Trim()
$env:COFFRE_COMMERCIAL='1'
$cfg=@{plugins=@{updater=@{pubkey=$env:COFFRE_UPDATE_PUBKEY;endpoints=@($env:COFFRE_UPDATE_URL)}};bundle=@{createUpdaterArtifacts=$true;windows=@{nsis=@{compression='zlib'};signCommand=@{cmd='powershell.exe';args=@('-NoProfile','-ExecutionPolicy','Bypass','-File',(Resolve-Path 'tools/sign_windows.ps1').Path,'%1')}}}}
$file=Join-Path $dir 'tauri.local.json'
[IO.File]::WriteAllText($file,($cfg|ConvertTo-Json -Depth 8))
if ($PreviousTestClient) {
    $cfg.version='0.1.99'
    $file=Join-Path $dir 'tauri.previous.json'
    [IO.File]::WriteAllText($file,($cfg|ConvertTo-Json -Depth 8))
    & node_modules/.bin/tauri.cmd build --no-bundle --config $file
    if ($LASTEXITCODE) {exit $LASTEXITCODE}
    $dest=New-Item -ItemType Directory -Force .build/update-client
    Copy-Item -LiteralPath 'src-tauri/target/release/ka.exe' -Destination (Join-Path $dest.FullName 'ka.exe') -Force
    exit 0
}
& node_modules/.bin/tauri.cmd build --config $file
exit $LASTEXITCODE
