# Puts the finished programs, the page and all licences into dist/doodlewright-windows-x64.zip.
# Build them first: sh tools/release.sh
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$built = if ($env:CARGO_TARGET_DIR) { "$env:CARGO_TARGET_DIR/release" } else { "$root/target/release" }
# Nobody needs to know in which folder it was built.
foreach ($name in "doodlewright.exe", "doodle.exe") {
    $inside = [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes("$built/$name"))
    if ($inside.IndexOf($env:USERPROFILE, [StringComparison]::OrdinalIgnoreCase) -ge 0) { throw "$name names a folder of this computer. Build it with tools/release.sh" }
}
$folder = "$root/dist/doodlewright-windows-x64"
if (Test-Path $folder) { Remove-Item $folder -Recurse -Force }
New-Item -ItemType Directory -Force "$folder/licences" | Out-Null
Copy-Item "$built/doodlewright.exe", "$built/doodle.exe", "$root/LICENSE" $folder
Copy-Item "$root/crates/ui/assets/Inter-OFL.txt", "$root/THIRD-PARTY.md" "$folder/licences"
$text = @'
Doodlewright 0.1.0

doodlewright.exe   the program with a window
doodle.exe         the same without a window: doodle --help

Start doodlewright.exe and press "Try the example", or drop your own photos on the window.
More: https://github.com/diellirexhaj/doodlewright
'@
Set-Content "$folder/README.txt" $text -Encoding utf8
$zip = "$folder.zip"
if (Test-Path $zip) { Remove-Item $zip }
# Compress-Archive writes backslashes into the names, which other systems do not understand.
& "$env:SystemRoot\System32\tar.exe" -a -c -f $zip -C "$root/dist" "doodlewright-windows-x64"
Get-Item $zip | Select-Object Name, Length
