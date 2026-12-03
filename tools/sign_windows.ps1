param([Parameter(Mandatory=$true)][string]$Target)
$ErrorActionPreference='Stop'
$tool = Get-ChildItem -Path "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\signtool.exe" | Sort-Object FullName -Descending | Select-Object -First 1
if (!$tool) {throw 'Windows SDK SignTool introuvable'}
if ($env:COFFRE_TEST_PFX) {
    & $tool.FullName sign /fd SHA256 /f $env:COFFRE_TEST_PFX $Target
} else {
    if (!$env:WINDOWS_SIGN_THUMBPRINT -or !$env:WINDOWS_TIMESTAMP_URL) {throw 'Identité Windows ou serveur horodateur absent'}
    & $tool.FullName sign /fd SHA256 /sha1 $env:WINDOWS_SIGN_THUMBPRINT /tr $env:WINDOWS_TIMESTAMP_URL /td SHA256 $Target
}
exit $LASTEXITCODE
