$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot -Parent)
$platform = 'x86_64-pc-windows-gnu'
$toolchain = "+stable-$platform"
$inputs = @{
    'data\russian.txt' = 'BA83A6C3B175E0A2258C775BD0D375AEBDB005512BBB03BF85D43181A4786BF8'
    'data\english.txt' = '3ED0C94610D8BCF7C11BBB49C56AA49C7234D32B66824DF91F554169E572DA48'
}
foreach ($file in $inputs.Keys) {
    if ((Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -ne $inputs[$file]) {
        throw "Check dictionary and update attribution before release: $file"
    }
}
cargo $toolchain test --locked
if ($LASTEXITCODE) { throw 'Tests failed' }
cargo $toolchain build --release --locked
if ($LASTEXITCODE) { throw 'Build failed' }
$meta = cargo $toolchain metadata --locked --format-version 1 --filter-platform $platform | ConvertFrom-Json
if ($LASTEXITCODE) { throw 'No package metadata' }
# Use a fresh staging directory. Never overwrite a running copy or include
# unrelated local files from a previous extraction in the public archive.
$stage = Join-Path $meta.target_directory ("package-" + [guid]::NewGuid().ToString('N'))
$target = Join-Path $stage 'Smena'
New-Item -ItemType Directory -Force -Path 'dist' | Out-Null
New-Item -ItemType Directory -Force -Path "$target\licenses" | Out-Null
Copy-Item -LiteralPath (Join-Path $meta.target_directory 'release\smena.exe') -Destination "$target\Smena.exe" -Force
Copy-Item -LiteralPath README.md, README.en.md, SOURCES.md, LICENSE -Destination $target -Force
New-Item -ItemType Directory -Force -Path "$target\docs" | Out-Null
Copy-Item -LiteralPath 'docs\smena.svg' -Destination "$target\docs" -Force
Copy-Item -LiteralPath 'licenses\danakt.txt', 'licenses\dwyl.txt' -Destination "$target\licenses" -Force

$notices = foreach ($p in $meta.packages) {
    if ($p.name -eq 'smena') { continue }
    $folder = Split-Path $p.manifest_path -Parent
    if ($p.license -notin @('MIT OR Apache-2.0','MIT','Unlicense OR MIT','(MIT OR Apache-2.0) AND Unicode-3.0')) {
        throw "Review new license: $($p.name) $($p.license)"
    }
    "===== $($p.name) $($p.version) | $($p.license) ====="
    "https://crates.io/crates/$($p.name)/$($p.version)"
    Get-Content -LiteralPath "$folder\LICENSE-MIT" -Raw -Encoding UTF8
    if ($p.license -match 'Unicode') { Get-Content -LiteralPath "$folder\LICENSE-UNICODE" -Raw -Encoding UTF8 }
}
$notices | Set-Content -LiteralPath "$target\licenses\crates.txt" -Encoding UTF8
$sysroot = rustc $toolchain --print sysroot
Copy-Item -LiteralPath "$sysroot\share\doc\rust\COPYRIGHT-library.html" -Destination "$target\licenses" -Force
New-Item -ItemType Directory -Force -Path "$target\licenses\rust-texts" | Out-Null
Get-ChildItem -LiteralPath "$sysroot\share\doc\rust\licenses" -File | Copy-Item -Destination "$target\licenses\rust-texts" -Force
$hash = (Get-FileHash -LiteralPath "$target\Smena.exe").Hash
"$hash  Smena.exe" | Set-Content -LiteralPath "$target\SHA256.txt" -Encoding ASCII
Compress-Archive -Path $target -DestinationPath 'dist\Smena-Windows-x64.zip' -Force
Get-FileHash -LiteralPath 'dist\Smena-Windows-x64.zip'
