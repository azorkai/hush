# Installs the one build tool hush needs on Windows besides Rust and the MSVC
# build tools: protoc (Protocol Buffers compiler), into .tools\protoc of this repo.
# Afterwards, put it on PATH for the current shell:
#   $env:PATH = "$PWD\.tools\protoc\bin;$env:PATH"
$ErrorActionPreference = "Stop"
$version = "36.2"
$dest = Join-Path $PSScriptRoot "..\.tools\protoc"
if (Test-Path (Join-Path $dest "bin\protoc.exe")) {
    Write-Host "protoc already in $dest"
    exit 0
}
New-Item -ItemType Directory -Force $dest | Out-Null
$zip = Join-Path $env:TEMP "protoc-$version-win64.zip"
Invoke-WebRequest -UseBasicParsing -Uri "https://github.com/protocolbuffers/protobuf/releases/download/v$version/protoc-$version-win64.zip" -OutFile $zip
Expand-Archive -Force $zip $dest
Remove-Item $zip
& (Join-Path $dest "bin\protoc.exe") --version
Write-Host "Now run:  `$env:PATH = `"$((Resolve-Path $dest).Path)\bin;`$env:PATH`""
