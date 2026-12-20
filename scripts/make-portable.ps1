# Builds the portable RUA: dist\RUA-portable-<version>.zip, laid out to be
# unzipped straight into a RetroBat folder (emulators\rua\RUA.exe).
#   npm run portable
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$version = (Get-Content src-tauri\tauri.conf.json -Raw | ConvertFrom-Json).version
npx tauri build --no-bundle
if ($LASTEXITCODE -ne 0) { throw "tauri build failed" }

$stage = Join-Path $root "dist\stage"
Remove-Item -Recurse -Force $stage -ErrorAction SilentlyContinue
$ruaDir = New-Item -ItemType Directory -Force (Join-Path $stage "emulators\rua")
Copy-Item src-tauri\target\release\RUA.exe $ruaDir
Copy-Item scripts\portable-readme.txt (Join-Path $ruaDir "README.txt")

$zip = Join-Path $root "dist\RUA-portable-$version.zip"
Remove-Item $zip -ErrorAction SilentlyContinue
Compress-Archive -Path (Join-Path $stage "*") -DestinationPath $zip
Remove-Item -Recurse -Force $stage
$hash = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
"Built $zip"
"SHA-256 $hash"
