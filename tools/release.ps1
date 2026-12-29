# Release build: ZIP for GitHub Releases, SHA-256, release notes and the download page.
# Usage: .\tools\release.ps1   → everything lands in dist\ (nothing is uploaded).
$ErrorActionPreference = 'Stop'
$root = Resolve-Path "$PSScriptRoot\.."
Set-Location $root

$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
cargo build --release -p astra-app
if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }

$zipName = "AstraClient-$version-windows-x64.zip"
$url = "https://github.com/10Majestic10/astraclient-releases/releases/download/v$version/$zipName"
$dist = Join-Path $root 'dist'
if (Test-Path $dist) { Remove-Item $dist -Recurse -Force -Confirm:$false }
$stage = Join-Path $dist 'Astra Client'
New-Item -ItemType Directory -Force $stage, (Join-Path $dist 'site') | Out-Null

function Expand-Template([string]$text, [string]$sha = '', [string]$size = '') {
    $text.Replace('{{VERSION}}', $version).Replace('{{ZIP}}', $zipName).Replace('{{URL}}', $url).Replace('{{SHA256}}', $sha).Replace('{{SIZE}}', $size)
}
# UTF-8 without BOM everywhere (PowerShell 5.1 would otherwise write ANSI or a BOM).
$utf8 = New-Object System.Text.UTF8Encoding $false
function Read-Utf8([string]$path) { [IO.File]::ReadAllText((Join-Path $root $path), $utf8) }
function Write-Utf8([string]$path, [string]$text) { [IO.File]::WriteAllText($path, $text, $utf8) }

Copy-Item target\release\astra-client.exe (Join-Path $stage 'AstraClient.exe')
Write-Utf8 (Join-Path $stage 'LIESMICH.txt') (Expand-Template (Read-Utf8 'release\LIESMICH.txt'))
$zip = Join-Path $dist $zipName
Compress-Archive -Path $stage -DestinationPath $zip

$sha = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
$size = '{0:N1} MB' -f ((Get-Item $zip).Length / 1MB)
Write-Utf8 (Join-Path $dist 'SHA256SUMS.txt') "$sha  $zipName`n"
Write-Utf8 (Join-Path $dist 'RELEASE_NOTES.md') (Expand-Template (Read-Utf8 'release\NOTES.md') $sha $size)
Write-Utf8 (Join-Path $dist 'site\index.html') (Expand-Template (Read-Utf8 'release\site\index.html') $sha $size)
Copy-Item assets\app\astra-512.png (Join-Path $dist 'site\astra-512.png')
Remove-Item $stage -Recurse -Force -Confirm:$false

"Version  $version"
"ZIP      $zip ($size)"
"SHA-256  $sha"
"Notes    $(Join-Path $dist 'RELEASE_NOTES.md')"
"Seite    $(Join-Path $dist 'site\index.html')"
