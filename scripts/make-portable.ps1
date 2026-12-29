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
Copy-Item LICENSE (Join-Path $ruaDir "LICENSE.txt")

$zip = Join-Path $root "dist\RUA-portable-$version.zip"
Remove-Item $zip -ErrorAction SilentlyContinue
# Not Compress-Archive: Windows PowerShell's writes "emulators\rua\RUA.exe"
# with backslashes, which the zip format doesn't allow
Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
$archive = [System.IO.Compression.ZipFile]::Open($zip, [System.IO.Compression.ZipArchiveMode]::Create)
try {
    foreach ($file in Get-ChildItem $stage -Recurse -File) {
        $name = $file.FullName.Substring($stage.Length + 1).Replace("\", "/")
        [void][System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $file.FullName, $name, [System.IO.Compression.CompressionLevel]::Optimal)
    }
} finally {
    $archive.Dispose()
}
Remove-Item -Recurse -Force $stage
$hash = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
"Built $zip"
"SHA-256 $hash"

# Signed with the project's key when it's on this PC: RUA only updates
# itself to a release whose zip has a matching .sig
$key = Join-Path $env:USERPROFILE ".rua-signing\rua-signing.key"
if (Test-Path $key) {
    Push-Location src-tauri
    cargo run -q --example rua-sign -- sign $key $zip
    $signed = $LASTEXITCODE
    Pop-Location
    if ($signed -ne 0) { throw "signing failed" }
} else {
    "Not signed: no key at $key (RUA won't update itself to this build)"
}
